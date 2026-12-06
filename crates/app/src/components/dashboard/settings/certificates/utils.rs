//! ≈ `components/dashboard/settings/certificates/utils.ts`: lectura mínima do DER dos
//! certificados PEM (data de caducidade e `CN`) e estado de caducidade para a lista.
//!
//! O percorrido ASN.1 é o mesmo que o de Dokploy, incluído o paso byte a byte do bucle
//! do `subject` cando un RDN non é o `CN`.

use std::sync::LazyLock;

use base64::Engine as _;
use chrono::{DateTime, Local, NaiveDateTime, TimeZone as _, Utc};
use regex::Regex;

static CERT: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(-----BEGIN CERTIFICATE-----[\s\S]*?-----END CERTIFICATE-----)").expect("regex"));
static MARKER: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"-----[^-]+-----").expect("regex"));

/// `splitCertificateChain`
pub fn split_certificate_chain(cert_data: &str) -> Vec<&str> {
    CERT.find_iter(cert_data).map(|m| m.as_str()).collect()
}

/// PEM → DER (`atob` sobre o base64 sen marcadores nin espazos).
fn decode(cert_data: &str) -> Option<Vec<u8>> {
    let b64: String = MARKER.replace_all(cert_data, "").chars().filter(|c| !c.is_whitespace()).collect();
    base64::engine::general_purpose::STANDARD.decode(b64).ok()
}

/// Cursor sobre o DER: `readLength` e `skipField` de `utils.ts`. Ler fóra do buffer
/// (en JS `undefined` → `NaN`) remata en `None`.
struct Der<'a> {
    der: &'a [u8],
    offset: usize,
}

impl Der<'_> {
    fn byte(&self, pos: usize) -> Option<u8> {
        self.der.get(pos).copied()
    }

    /// `der[offset++]`
    fn next(&mut self) -> Option<u8> {
        let b = self.byte(self.offset)?;
        self.offset += 1;
        Some(b)
    }

    /// `readLength(pos)` → `(length, offset)`.
    fn read_length(&self, mut pos: usize) -> Option<(usize, usize)> {
        let mut len = self.byte(pos)? as usize;
        pos += 1;
        if len & 0x80 != 0 {
            let bytes = len & 0x7f;
            len = 0;
            for _ in 0..bytes {
                len = (len << 8) + self.byte(pos)? as usize;
                pos += 1;
            }
        }
        Some((len, pos))
    }

    /// Salta a etiqueta e a lonxitude e queda ao comezo do contido.
    fn enter(&mut self) -> Option<usize> {
        let (len, pos) = self.read_length(self.offset)?;
        self.offset = pos;
        Some(len)
    }

    /// `skipField`: etiqueta + lonxitude + contido.
    fn skip_field(&mut self) -> Option<()> {
        self.offset += 1;
        let (len, pos) = self.read_length(self.offset)?;
        self.offset = pos + len;
        Some(())
    }

    /// Ata o comezo dos campos de `tbsCertificate` (despois da `version` opcional).
    fn tbs(der: &[u8]) -> Option<Der<'_>> {
        let mut d = Der { der, offset: 0 };
        if d.next()? != 0x30 {
            return None;
        }
        d.enter()?;
        if d.next()? != 0x30 {
            return None;
        }
        d.enter()?;
        if d.byte(d.offset)? == 0xa0 {
            d.skip_field()?;
        }
        Some(d)
    }
}

/// `parseTime`: `UTCTime` (13 caracteres) ou `GeneralizedTime` (15).
fn parse_time(s: &str) -> Option<DateTime<Utc>> {
    let full = match s.len() {
        13 => {
            let year: i32 = s.get(0..2)?.parse().ok()?;
            let full_year = if year < 50 { 2000 + year } else { 1900 + year };
            format!("{full_year}{}", s.get(2..12)?)
        }
        15 => s.get(0..14)?.to_string(),
        _ => return None,
    };
    let naive = NaiveDateTime::parse_from_str(&full, "%Y%m%d%H%M%S").ok()?;
    Some(Utc.from_utc_datetime(&naive))
}

/// `extractExpirationDate`: o `notAfter` do certificado.
pub fn extract_expiration_date(cert_data: &str) -> Option<DateTime<Utc>> {
    let der = decode(cert_data)?;
    let mut d = Der::tbs(&der)?;
    // serialNumber, signature, issuer
    for _ in 0..3 {
        let tag = d.byte(d.offset)?;
        if tag != 0x30 && tag != 0x02 {
            return None;
        }
        d.skip_field()?;
    }
    if d.next()? != 0x30 {
        return None;
    }
    d.enter()?;
    // notBefore
    d.skip_field()?;
    // notAfter
    d.offset += 1;
    let (len, pos) = d.read_length(d.offset)?;
    let bytes = der.get(pos..pos + len)?;
    parse_time(&String::from_utf8_lossy(bytes))
}

/// `extractCommonName`: o `CN` (OID 2.5.4.3) do `subject`.
pub fn extract_common_name(cert_data: &str) -> Option<String> {
    let der = decode(cert_data)?;
    let mut d = Der::tbs(&der)?;
    // serialNumber, signature, issuer, validity
    for _ in 0..4 {
        d.skip_field()?;
    }
    if d.next()? != 0x30 {
        return None;
    }
    let subject_len = d.enter()?;
    let subject_end = d.offset + subject_len;
    while d.offset < subject_end {
        if d.next()? != 0x31 {
            continue;
        }
        d.enter()?;
        if d.next()? != 0x30 {
            continue;
        }
        d.enter()?;
        if d.next()? != 0x06 {
            continue;
        }
        let oid_len = d.enter()?;
        let oid = der.get(d.offset..d.offset + oid_len)?;
        d.offset += oid_len;
        if oid == [0x55, 0x04, 0x03] {
            d.offset += 1; // tipo de cadea
            let (len, pos) = d.read_length(d.offset)?;
            let bytes = der.get(pos..pos + len)?;
            return Some(String::from_utf8_lossy(bytes).into_owned());
        }
    }
    None
}

/// `extractLeafCommonName`: o `CN` do primeiro certificado da cadea.
pub fn extract_leaf_common_name(cert_data: &str) -> Option<String> {
    split_certificate_chain(cert_data).first().and_then(|c| extract_common_name(c))
}

/// `getEarliestExpirationDate`
pub fn get_earliest_expiration_date(cert_data: &str) -> Option<DateTime<Utc>> {
    split_certificate_chain(cert_data)
        .into_iter()
        .filter_map(extract_expiration_date)
        .min()
}

/// `getCertificateChainInfo` → `(isChain, count)`.
pub fn get_certificate_chain_info(cert_data: &str) -> (bool, usize) {
    let count = cert_data.matches("-----BEGIN CERTIFICATE-----").count();
    if count > 1 { (true, count) } else { (false, 1) }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    Unknown,
    Expired,
    Warning,
    Valid,
}

/// `{ status, className, message }`: a cor sae de `status` (`text-red-500`,
/// `text-yellow-500` ou `text-muted-foreground`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Expiration {
    pub status: Status,
    pub message: String,
}

/// `toLocaleDateString([], { year: "numeric", month: "long", day: "numeric" })`
fn locale_date(date: DateTime<Utc>) -> String {
    date.with_timezone(&Local).format("%B %-d, %Y").to_string()
}

fn status_for(expiration: Option<DateTime<Utc>>, now: DateTime<Utc>) -> Expiration {
    let Some(date) = expiration else {
        return Expiration {
            status: Status::Unknown,
            message: "Could not determine expiration".into(),
        };
    };
    // `Math.ceil(ms / día)`
    let ms = (date - now).num_milliseconds();
    let day = 86_400_000;
    let days = ms.div_euclid(day) + i64::from(ms.rem_euclid(day) != 0);
    if days < 0 {
        Expiration {
            status: Status::Expired,
            message: format!("Expired on {}", locale_date(date)),
        }
    } else if days <= 30 {
        Expiration {
            status: Status::Warning,
            message: format!("Expires in {days} days"),
        }
    } else {
        Expiration {
            status: Status::Valid,
            message: format!("Expires {}", locale_date(date)),
        }
    }
}

/// `getExpirationStatus`: nunha cadea, a caducidade máis próxima.
pub fn get_expiration_status(cert_data: &str, now: DateTime<Utc>) -> Expiration {
    let (is_chain, _) = get_certificate_chain_info(cert_data);
    let date = if is_chain {
        get_earliest_expiration_date(cert_data)
    } else {
        extract_expiration_date(cert_data)
    };
    status_for(date, now)
}

/// Un elemento de `getCertificateChainExpirationDetails`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChainCert {
    pub label: String,
    pub common_name: Option<String>,
    pub expiration: Expiration,
}

/// `getCertificateChainExpirationDetails`
pub fn get_certificate_chain_expiration_details(cert_data: &str, now: DateTime<Utc>) -> Vec<ChainCert> {
    split_certificate_chain(cert_data)
        .into_iter()
        .enumerate()
        .map(|(index, cert)| {
            let date = extract_expiration_date(cert);
            ChainCert {
                label: if index == 0 && date.is_some() {
                    format!("Certificate {} (Leaf)", index + 1)
                } else {
                    format!("Certificate {}", index + 1)
                },
                common_name: extract_common_name(cert),
                expiration: status_for(date, now),
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `/O=Test/CN=example.com`, `notAfter=Dec 3 17:00:34 2036 GMT` (UTCTime).
    const LEAF: &str = "-----BEGIN CERTIFICATE-----
MIIBfTCCASSgAwIBAgIUdVlt1fvt3FSJNursiWcO3fFCjCYwCgYIKoZIzj0EAwIw
JTENMAsGA1UECgwEVGVzdDEUMBIGA1UEAwwLZXhhbXBsZS5jb20wHhcNMjYxMjA2
MTcwMDM0WhcNMzYxMjAzMTcwMDM0WjAlMQ0wCwYDVQQKDARUZXN0MRQwEgYDVQQD
DAtleGFtcGxlLmNvbTBZMBMGByqGSM49AgEGCCqGSM49AwEHA0IABIX1LaRgdWDe
1IACGxaOOD4RRtZb/8WDoGN0A41T0rDx/QeSIw76avVrZCr493dCWOA/VC8DPKRC
Qt4nsifwb/KjMjAwMB0GA1UdDgQWBBQZf4ssze9VvDSc5188MghlfwDHYDAPBgNV
HRMBAf8EBTADAQH/MAoGCCqGSM49BAMCA0cAMEQCICwkxv7jU5IJ5Vwv1dBnTt25
7QamEyQWp0XcsppQBBvpAiBa2owajJMFPxWWc+usRp+KGLFjQby9PSnzXuJlog1S
Og==
-----END CERTIFICATE-----";

    /// `/CN=Test Root CA`, `notAfter=Jan 1 00:00:00 2055 GMT` (GeneralizedTime).
    const ROOT: &str = "-----BEGIN CERTIFICATE-----
MIIBZTCCAQqgAwIBAgIUVXljkpJSdt/AdYlfuifVnCCWjAYwCgYIKoZIzj0EAwIw
FzEVMBMGA1UEAwwMVGVzdCBSb290IENBMCAXDTI2MTIwNjE3MDAzNFoYDzIwNTUw
MTAxMDAwMDAwWjAXMRUwEwYDVQQDDAxUZXN0IFJvb3QgQ0EwWTATBgcqhkjOPQIB
BggqhkjOPQMBBwNCAATof6CaKlPS/2tYXL9Zz1VxgQauQVSZKUGCPQTSNJpYgx3j
C/U0ghMj7ffjra182gucyggcdy1a8YFw0M5cItjXozIwMDAdBgNVHQ4EFgQUckWS
0SXkIj+TQJDNQn6hGM4SiywwDwYDVR0TAQH/BAUwAwEB/zAKBggqhkjOPQQDAgNJ
ADBGAiEA3DLSh+Ak7oORgzgttyjH143NGJWwPmEsOsi8TsvRmcMCIQCDYHA8X1bZ
+Vd9cdqT8yHEsU2jROr/jGcD2dTYA6Oeew==
-----END CERTIFICATE-----";

    fn utc(s: &str) -> DateTime<Utc> {
        s.parse().unwrap()
    }

    #[test]
    fn parses_expiration_and_common_name() {
        assert_eq!(extract_expiration_date(LEAF), Some(utc("2036-12-03T17:00:34Z")));
        assert_eq!(extract_expiration_date(ROOT), Some(utc("2055-01-01T00:00:00Z")));
        assert_eq!(extract_common_name(LEAF).as_deref(), Some("example.com"));
        assert_eq!(extract_common_name(ROOT).as_deref(), Some("Test Root CA"));
        assert_eq!(extract_expiration_date("garbage"), None);
        assert_eq!(extract_common_name("-----BEGIN CERTIFICATE-----\nAAAA\n-----END CERTIFICATE-----"), None);
    }

    #[test]
    fn chains() {
        let chain = format!("{LEAF}\n{ROOT}\n");
        assert_eq!(split_certificate_chain(&chain).len(), 2);
        assert_eq!(get_certificate_chain_info(&chain), (true, 2));
        assert_eq!(get_certificate_chain_info(LEAF), (false, 1));
        assert_eq!(get_certificate_chain_info(""), (false, 1));
        assert_eq!(extract_leaf_common_name(&chain).as_deref(), Some("example.com"));
        assert_eq!(get_earliest_expiration_date(&chain), Some(utc("2036-12-03T17:00:34Z")));
        let details = get_certificate_chain_expiration_details(&chain, utc("2030-01-01T00:00:00Z"));
        assert_eq!(details[0].label, "Certificate 1 (Leaf)");
        assert_eq!(details[1].label, "Certificate 2");
        assert_eq!(details[1].common_name.as_deref(), Some("Test Root CA"));
    }

    #[test]
    fn expiration_status() {
        let s = get_expiration_status(LEAF, utc("2036-12-01T17:00:34Z"));
        assert_eq!((s.status, s.message.as_str()), (Status::Warning, "Expires in 2 days"));
        // `Math.ceil`: 1 ms antes xa conta como un día.
        let s = get_expiration_status(LEAF, utc("2036-12-03T17:00:33Z"));
        assert_eq!(s.message, "Expires in 1 days");
        assert_eq!(get_expiration_status(LEAF, utc("2030-01-01T00:00:00Z")).status, Status::Valid);
        assert_eq!(get_expiration_status(LEAF, utc("2037-01-01T00:00:00Z")).status, Status::Expired);
        assert_eq!(get_expiration_status("nope", utc("2030-01-01T00:00:00Z")).status, Status::Unknown);
    }
}
