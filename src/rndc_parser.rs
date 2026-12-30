// Copyright (c) 2025 Erick Bourgeois, firestoned
// SPDX-License-Identifier: MIT

//! RNDC output parser
//!
//! This module provides parsers for BIND9 RNDC command outputs using nom.
//!
//! # Examples
//!
//! ```rust
//! use bindcar::rndc_parser::parse_showzone;
//!
//! let output = r#"zone "example.com" { type primary; file "/var/cache/bind/example.com.zone"; };"#;
//! let config = parse_showzone(output).unwrap();
//! assert_eq!(config.zone_name, "example.com");
//! ```

use crate::rndc_types::{
    AutoDnssecMode, CheckNamesMode, DnsClass, ForwardMode, ForwarderSpec, MasterfileFormat,
    NotifyMode, PrimarySpec, ZoneConfig, ZoneType,
};
use nom::{
    branch::alt,
    bytes::complete::{tag, take_until, take_while1},
    character::complete::{char, multispace0},
    combinator::{map, opt, recognize},
    multi::many0,
    sequence::{delimited, preceded, terminated},
    IResult, Parser,
};
use std::net::IpAddr;
use thiserror::Error;

/// RNDC parse errors
#[derive(Debug, Error)]
pub enum RndcParseError {
    #[error("Parse error: {0}")]
    ParseError(String),

    #[error("Invalid zone type: {0}")]
    InvalidZoneType(String),

    #[error("Invalid DNS class: {0}")]
    InvalidDnsClass(String),

    #[error("Invalid IP address: {0}")]
    InvalidIpAddress(String),

    #[error("Missing required field: {0}")]
    MissingField(String),

    #[error("Incomplete input")]
    Incomplete,
}

pub type ParseResult<T> = Result<T, RndcParseError>;

// ========== Common Parser Primitives ==========

/// Skip whitespace around a parser
fn ws<'a, F, O>(inner: F) -> impl Parser<&'a str, Output = O, Error = nom::error::Error<&'a str>>
where
    F: Parser<&'a str, Output = O, Error = nom::error::Error<&'a str>>,
{
    delimited(multispace0, inner, multispace0)
}

/// Parse a semicolon
fn semicolon(input: &str) -> IResult<&str, char> {
    ws(char(';')).parse(input)
}

/// Parse a quoted string: "example"
pub(crate) fn quoted_string(input: &str) -> IResult<&str, String> {
    let (input, content) = delimited(char('"'), take_until("\""), char('"')).parse(input)?;
    Ok((input, content.to_string()))
}

/// Parse an identifier (alphanumeric with hyphens and underscores)
fn identifier(input: &str) -> IResult<&str, &str> {
    take_while1(|c: char| c.is_alphanumeric() || c == '_' || c == '-')(input)
}

/// Prefix length of a single IPv4 host.
const IPV4_HOST_PREFIX_LEN: u8 = 32;
/// Prefix length of a single IPv6 host.
const IPV6_HOST_PREFIX_LEN: u8 = 128;

/// Parse a single host address (IPv4 or IPv6), optionally with a full-length
/// host prefix.
///
/// Accepted: `192.168.1.1`, `192.168.1.1/32`, `2001:db8::1`, `2001:db8::1/128`.
///
/// A network prefix such as `10.0.0.0/8` is rejected rather than truncated to
/// its base address: the typed model stores single hosts, so accepting it
/// would silently narrow an ACL when a PATCH writes the zone back. Callers
/// fall back to preserving the whole directive verbatim.
pub(crate) fn ip_addr(input: &str) -> IResult<&str, IpAddr> {
    // Try to parse as much as possible that looks like an IP address
    let (input, addr_str) = recognize(take_while1(|c: char| {
        c.is_ascii_hexdigit() || c == '.' || c == ':'
    }))
    .parse(input)?;

    // Try to parse the string as an IP address
    let addr = match addr_str.parse::<IpAddr>() {
        Ok(addr) => addr,
        Err(_) => {
            return Err(nom::Err::Error(nom::error::Error::new(
                input,
                nom::error::ErrorKind::Verify,
            )))
        }
    };

    // An optional prefix is accepted only when it denotes exactly this host.
    let (rest, prefix) = opt(preceded(
        char('/'),
        take_while1(|c: char| c.is_ascii_digit()),
    ))
    .parse(input)?;
    if let Some(prefix) = prefix {
        let host_len = if addr.is_ipv4() {
            IPV4_HOST_PREFIX_LEN
        } else {
            IPV6_HOST_PREFIX_LEN
        };
        if prefix.parse::<u8>().ok() != Some(host_len) {
            return Err(nom::Err::Error(nom::error::Error::new(
                input,
                nom::error::ErrorKind::Verify,
            )));
        }
    }

    Ok((rest, addr))
}

/// Recognize a balanced `{ ... }` block, including nested blocks and quoted
/// strings, and return it whole (outer braces included).
///
/// `take_until("}")` stops at the first closing brace, which truncates ACLs
/// such as `{ !{ 192.0.2.9; }; any; }` and lets the remainder be parsed as
/// bogus statements.
fn balanced_block(input: &str) -> IResult<&str, &str> {
    let (body, _) = multispace0(input)?;
    if !body.starts_with('{') {
        return Err(nom::Err::Error(nom::error::Error::new(
            input,
            nom::error::ErrorKind::Char,
        )));
    }

    let mut depth = 0usize;
    let mut in_quotes = false;
    for (idx, ch) in body.char_indices() {
        match ch {
            '"' => in_quotes = !in_quotes,
            '{' if !in_quotes => depth += 1,
            '}' if !in_quotes => {
                depth -= 1;
                if depth == 0 {
                    let end = idx + ch.len_utf8();
                    return Ok((&body[end..], &body[..end]));
                }
            }
            _ => {}
        }
    }

    Err(nom::Err::Error(nom::error::Error::new(
        input,
        nom::error::ErrorKind::TakeUntil,
    )))
}

/// Parse the inside of an ACL block when every element is a plain host
/// address: `{ 192.0.2.1; 2001:db8::1/128; }`. Anything else (keys, network
/// prefixes, negation, named ACLs such as `none`, nested blocks) fails, so the
/// caller keeps the directive verbatim.
fn plain_host_acl(block: &str) -> Option<Vec<IpAddr>> {
    let result: IResult<&str, Vec<IpAddr>> = delimited(
        ws(char('{')),
        many0(terminated(ws(ip_addr), semicolon)),
        ws(char('}')),
    )
    .parse(block);
    match result {
        Ok((rest, addrs)) if rest.trim().is_empty() => Some(addrs),
        _ => None,
    }
}

/// Parse IP address with optional port
pub(crate) fn ip_with_port(input: &str) -> IResult<&str, PrimarySpec> {
    let (input, addr) = ws(ip_addr).parse(input)?;
    let (input, port) = opt(preceded(
        ws(tag("port")),
        map(take_while1(|c: char| c.is_numeric()), |s: &str| {
            s.parse::<u16>().ok()
        }),
    ))
    .parse(input)?;

    Ok((
        input,
        PrimarySpec {
            address: addr,
            port: port.flatten(),
        },
    ))
}

/// Parse a list of IP addresses: { addr; addr; }
fn ip_list(input: &str) -> IResult<&str, Vec<IpAddr>> {
    delimited(
        ws(char('{')),
        many0(terminated(ws(ip_addr), semicolon)),
        ws(char('}')),
    )
    .parse(input)
}

/// Parse a list of primary specs: { addr; addr port 5353; }
fn primary_list(input: &str) -> IResult<&str, Vec<PrimarySpec>> {
    delimited(
        ws(char('{')),
        many0(terminated(ip_with_port, semicolon)),
        ws(char('}')),
    )
    .parse(input)
}

// ========== Zone Configuration Parser ==========

/// Statement types within a zone configuration
#[derive(Debug)]
#[allow(dead_code)]
enum ZoneStatement {
    // Core
    Type(ZoneType),
    File(String),

    // Primary/Secondary
    Primaries(Vec<PrimarySpec>),
    AlsoNotify(Vec<IpAddr>),
    Notify(NotifyMode),

    // Access Control
    AllowQuery(Vec<IpAddr>),
    AllowTransfer(Vec<IpAddr>),
    AllowUpdate(Vec<IpAddr>),
    AllowUpdateRaw(String),
    AllowUpdateForwarding(Vec<IpAddr>),
    AllowNotify(Vec<IpAddr>),

    // Transfer Control
    MaxTransferTimeIn(u32),
    MaxTransferTimeOut(u32),
    MaxTransferIdleIn(u32),
    MaxTransferIdleOut(u32),
    TransferSource(IpAddr),
    TransferSourceV6(IpAddr),
    NotifySource(IpAddr),
    NotifySourceV6(IpAddr),

    // Dynamic Updates
    UpdatePolicy(String),
    Journal(String),
    IxfrFromDifferences(bool),

    // DNSSEC
    InlineSigning(bool),
    AutoDnssec(AutoDnssecMode),
    KeyDirectory(String),
    SigValidityInterval(u32),
    DnskeySigValidity(u32),

    // Forwarding
    Forward(ForwardMode),
    Forwarders(Vec<ForwarderSpec>),

    // Zone Maintenance
    CheckNames(CheckNamesMode),
    CheckMx(CheckNamesMode),
    CheckIntegrity(bool),
    MasterfileFormat(MasterfileFormat),
    MaxZoneTtl(u32),

    // Refresh/Retry
    MaxRefreshTime(u32),
    MinRefreshTime(u32),
    MaxRetryTime(u32),
    MinRetryTime(u32),

    // Miscellaneous
    MultiMaster(bool),
    RequestIxfr(bool),
    RequestExpire(bool),

    // Catch-all for unknown options
    Unknown(String, String), // (option_name, raw_value)
}

/// Parse zone type statement: type primary;
fn parse_type_statement(input: &str) -> IResult<&str, ZoneStatement> {
    let (input, _) = ws(tag("type")).parse(input)?;
    let (input, type_str) = ws(identifier).parse(input)?;
    let (input, _) = semicolon(input)?;

    let zone_type = ZoneType::parse(type_str).ok_or_else(|| {
        nom::Err::Error(nom::error::Error::new(input, nom::error::ErrorKind::Verify))
    })?;

    Ok((input, ZoneStatement::Type(zone_type)))
}

/// Parse file statement: file "/path/to/file";
fn parse_file_statement(input: &str) -> IResult<&str, ZoneStatement> {
    let (input, _) = ws(tag("file")).parse(input)?;
    let (input, file) = ws(quoted_string).parse(input)?;
    let (input, _) = semicolon(input)?;
    Ok((input, ZoneStatement::File(file)))
}

/// Parse primaries statement: primaries { addr; addr port 5353; };
/// Also handles legacy "masters" keyword
fn parse_primaries_statement(input: &str) -> IResult<&str, ZoneStatement> {
    let (input, _) = ws(alt((tag("primaries"), tag("masters")))).parse(input)?;
    let (input, primaries) = primary_list(input)?;
    let (input, _) = semicolon(input)?;
    Ok((input, ZoneStatement::Primaries(primaries)))
}

/// Parse also-notify statement: also-notify { addr; addr; };
fn parse_also_notify_statement(input: &str) -> IResult<&str, ZoneStatement> {
    let (input, _) = ws(tag("also-notify")).parse(input)?;
    let (input, addrs) = ip_list(input)?;
    let (input, _) = semicolon(input)?;
    Ok((input, ZoneStatement::AlsoNotify(addrs)))
}

/// Parse allow-transfer statement: allow-transfer { addr; addr; };
fn parse_allow_transfer_statement(input: &str) -> IResult<&str, ZoneStatement> {
    let (input, _) = ws(tag("allow-transfer")).parse(input)?;
    let (input, addrs) = ip_list(input)?;
    let (input, _) = semicolon(input)?;
    Ok((input, ZoneStatement::AllowTransfer(addrs)))
}

/// Parse allow-update statement.
///
/// A list of plain host addresses becomes the typed
/// [`ZoneStatement::AllowUpdate`]. Anything the typed model cannot represent
/// exactly (key references, network prefixes, negation, `none`, `any`,
/// `localhost`, nested blocks) is kept verbatim as
/// [`ZoneStatement::AllowUpdateRaw`], so a PATCH of an unrelated field writes
/// it back unchanged instead of narrowing or dropping it.
fn parse_allow_update_statement(input: &str) -> IResult<&str, ZoneStatement> {
    let (input, _) = ws(tag("allow-update")).parse(input)?;
    let (input, block) = balanced_block(input)?;
    let (input, _) = semicolon(input)?;

    match plain_host_acl(block) {
        Some(addrs) => Ok((input, ZoneStatement::AllowUpdate(addrs))),
        None => Ok((input, ZoneStatement::AllowUpdateRaw(format!("{block};")))),
    }
}

/// Parse an unknown/generic zone statement (catch-all)
/// Format: option-name value; or option-name { ... };
fn parse_unknown_statement(input: &str) -> IResult<&str, ZoneStatement> {
    // Parse the option name
    let (input, option_name) = ws(identifier).parse(input)?;

    // Capture starting position for value
    let start_input = input;

    // Try to parse value - could be a simple value or a block
    let (input, _value) = alt((
        // Block value, nested braces included: { ... };
        balanced_block,
        // Simple value (anything until semicolon)
        take_until(";"),
    ))
    .parse(input)?;

    // Calculate raw value
    let value_len = start_input.len() - input.len();
    let raw_value = start_input[..value_len].trim().to_string();

    let (input, _) = semicolon(input)?;

    Ok((
        input,
        ZoneStatement::Unknown(option_name.to_string(), raw_value),
    ))
}

/// Parse any zone statement
fn parse_zone_statement(input: &str) -> IResult<&str, ZoneStatement> {
    alt((
        parse_type_statement,
        parse_file_statement,
        parse_primaries_statement,
        parse_also_notify_statement,
        parse_allow_transfer_statement,
        parse_allow_update_statement,
        // Catch-all for unknown options (must be last)
        parse_unknown_statement,
    ))
    .parse(input)
}

/// Parse complete zone configuration from showzone output
///
/// Parses output from `rndc showzone <zonename>` which has the format:
/// ```text
/// zone "example.com" { type primary; file "/path"; };
/// ```
///
/// Or with optional class:
/// ```text
/// zone "example.com" IN { type primary; file "/path"; };
/// ```
fn parse_zone_config_internal(input: &str) -> IResult<&str, ZoneConfig> {
    // Parse: zone "name" [class] { statements };
    let (input, _) = ws(tag("zone")).parse(input)?;
    let (input, zone_name) = ws(quoted_string).parse(input)?;

    // Optional class (IN, CH, HS)
    let (input, class) = opt(ws(alt((tag("IN"), tag("CH"), tag("HS"))))).parse(input)?;
    let class = match class {
        Some("IN") => DnsClass::IN,
        Some("CH") => DnsClass::CH,
        Some("HS") => DnsClass::HS,
        _ => DnsClass::IN, // Default to IN
    };

    // Parse zone block
    let (input, statements) =
        delimited(ws(char('{')), many0(parse_zone_statement), ws(tag("};"))).parse(input)?;

    // Build ZoneConfig from statements
    let mut config = ZoneConfig::new(zone_name, ZoneType::Primary); // Default type
    config.class = class;

    for stmt in statements {
        match stmt {
            // Core
            ZoneStatement::Type(t) => config.zone_type = t,
            ZoneStatement::File(f) => config.file = Some(f),

            // Primary/Secondary
            ZoneStatement::Primaries(p) => config.primaries = Some(p),
            ZoneStatement::AlsoNotify(a) => config.also_notify = Some(a),
            ZoneStatement::Notify(n) => config.notify = Some(n),

            // Access Control
            ZoneStatement::AllowQuery(a) => config.allow_query = Some(a),
            ZoneStatement::AllowTransfer(a) => config.allow_transfer = Some(a),
            ZoneStatement::AllowUpdate(a) => config.allow_update = Some(a),
            ZoneStatement::AllowUpdateRaw(raw) => config.allow_update_raw = Some(raw),
            ZoneStatement::AllowUpdateForwarding(a) => config.allow_update_forwarding = Some(a),
            ZoneStatement::AllowNotify(a) => config.allow_notify = Some(a),

            // Transfer Control
            ZoneStatement::MaxTransferTimeIn(v) => config.max_transfer_time_in = Some(v),
            ZoneStatement::MaxTransferTimeOut(v) => config.max_transfer_time_out = Some(v),
            ZoneStatement::MaxTransferIdleIn(v) => config.max_transfer_idle_in = Some(v),
            ZoneStatement::MaxTransferIdleOut(v) => config.max_transfer_idle_out = Some(v),
            ZoneStatement::TransferSource(ip) => config.transfer_source = Some(ip),
            ZoneStatement::TransferSourceV6(ip) => config.transfer_source_v6 = Some(ip),
            ZoneStatement::NotifySource(ip) => config.notify_source = Some(ip),
            ZoneStatement::NotifySourceV6(ip) => config.notify_source_v6 = Some(ip),

            // Dynamic Updates
            ZoneStatement::UpdatePolicy(p) => config.update_policy = Some(p),
            ZoneStatement::Journal(j) => config.journal = Some(j),
            ZoneStatement::IxfrFromDifferences(v) => config.ixfr_from_differences = Some(v),

            // DNSSEC
            ZoneStatement::InlineSigning(v) => config.inline_signing = Some(v),
            ZoneStatement::AutoDnssec(m) => config.auto_dnssec = Some(m),
            ZoneStatement::KeyDirectory(d) => config.key_directory = Some(d),
            ZoneStatement::SigValidityInterval(v) => config.sig_validity_interval = Some(v),
            ZoneStatement::DnskeySigValidity(v) => config.dnskey_sig_validity = Some(v),

            // Forwarding
            ZoneStatement::Forward(m) => config.forward = Some(m),
            ZoneStatement::Forwarders(f) => config.forwarders = Some(f),

            // Zone Maintenance
            ZoneStatement::CheckNames(m) => config.check_names = Some(m),
            ZoneStatement::CheckMx(m) => config.check_mx = Some(m),
            ZoneStatement::CheckIntegrity(v) => config.check_integrity = Some(v),
            ZoneStatement::MasterfileFormat(f) => config.masterfile_format = Some(f),
            ZoneStatement::MaxZoneTtl(v) => config.max_zone_ttl = Some(v),

            // Refresh/Retry
            ZoneStatement::MaxRefreshTime(v) => config.max_refresh_time = Some(v),
            ZoneStatement::MinRefreshTime(v) => config.min_refresh_time = Some(v),
            ZoneStatement::MaxRetryTime(v) => config.max_retry_time = Some(v),
            ZoneStatement::MinRetryTime(v) => config.min_retry_time = Some(v),

            // Miscellaneous
            ZoneStatement::MultiMaster(v) => config.multi_master = Some(v),
            ZoneStatement::RequestIxfr(v) => config.request_ixfr = Some(v),
            ZoneStatement::RequestExpire(v) => config.request_expire = Some(v),

            // Catch-all — with promotions for directives that must be typed.
            // `dnssec-policy` and `inline-signing` are first-class fields
            // (ADR-0001): leaving them in raw_options would emit the
            // directive twice whenever the modify path also sets the typed
            // field, and the policy must survive round-trips structurally,
            // not by catch-all luck.
            ZoneStatement::Unknown(key, value) => match key.as_str() {
                "dnssec-policy" => {
                    config.dnssec_policy = Some(value.trim().trim_matches('"').to_string());
                }
                "inline-signing" => {
                    config.inline_signing = Some(value.trim() == "yes");
                }
                _ => {
                    config.raw_options.insert(key, value);
                }
            },
        }
    }

    Ok((input, config))
}

/// Parse `rndc showzone` output
///
/// # Examples
///
/// ```rust
/// use bindcar::rndc_parser::parse_showzone;
///
/// let output = r#"zone "example.com" { type primary; file "/var/cache/bind/example.com.zone"; };"#;
/// let config = parse_showzone(output).unwrap();
/// assert_eq!(config.zone_name, "example.com");
/// ```
pub fn parse_showzone(input: &str) -> ParseResult<ZoneConfig> {
    match parse_zone_config_internal(input.trim()) {
        Ok((_, config)) => Ok(config),
        Err(nom::Err::Error(e)) | Err(nom::Err::Failure(e)) => {
            Err(RndcParseError::ParseError(format!("Parse failed: {:?}", e)))
        }
        Err(nom::Err::Incomplete(_)) => Err(RndcParseError::Incomplete),
    }
}
