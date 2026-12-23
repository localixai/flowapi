//! The pinned specification texts the ledger reads (`conformance/specs/`, `SOURCE.md`).

/// How a text is written.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    /// The OAI's Markdown.
    Markdown,
    /// An xml2rfc v2 source.
    Rfc,
    /// An RFCXML v3 source, as the RFC Editor publishes it (`rfcNNNN.xml`).
    RfcXml,
    /// An RFC's plain text, as the RFC Editor publishes it (`rfcNNNN.txt`), for the RFCs that
    /// have no XML there.
    RfcText,
    /// The JSON-RPC specification's page.
    Html,
}

/// One pinned text.
#[derive(Debug, Clone, Copy)]
pub struct Source {
    /// `openapi`, `json-schema`, `rfc` or `json-rpc`.
    pub spec: &'static str,
    /// The release: `3.1.2`, `2020-12`; an RFC's number.
    pub version: &'static str,
    /// The path under `conformance/specs/`.
    pub file: &'static str,
    /// What every id from this text starts with.
    pub prefix: &'static str,
    /// How it is written.
    pub format: Format,
}

/// Every text, in the order the report lists them.
pub const SOURCES: [Source; 12] = [
    Source {
        spec: "openapi",
        version: "2.0",
        file: "openapi/2.0.md",
        prefix: "oas-2.0",
        format: Format::Markdown,
    },
    Source {
        spec: "openapi",
        version: "3.0.4",
        file: "openapi/3.0.4.md",
        prefix: "oas-3.0",
        format: Format::Markdown,
    },
    Source {
        spec: "openapi",
        version: "3.1.2",
        file: "openapi/3.1.2.md",
        prefix: "oas-3.1",
        format: Format::Markdown,
    },
    Source {
        spec: "openapi",
        version: "3.2.1",
        file: "openapi/3.2.1.md",
        prefix: "oas-3.2",
        format: Format::Markdown,
    },
    Source {
        spec: "json-schema",
        version: "2020-12",
        file: "json-schema-2020-12/jsonschema-core.xml",
        prefix: "jsonschema-2020-12.core",
        format: Format::Rfc,
    },
    Source {
        spec: "json-schema",
        version: "2020-12",
        file: "json-schema-2020-12/jsonschema-validation.xml",
        prefix: "jsonschema-2020-12.validation",
        format: Format::Rfc,
    },
    Source {
        spec: "rfc",
        version: "6749",
        file: "rfc/rfc6749.txt",
        prefix: "rfc6749",
        format: Format::RfcText,
    },
    Source {
        spec: "rfc",
        version: "6750",
        file: "rfc/rfc6750.txt",
        prefix: "rfc6750",
        format: Format::RfcText,
    },
    Source {
        spec: "rfc",
        version: "7578",
        file: "rfc/rfc7578.txt",
        prefix: "rfc7578",
        format: Format::RfcText,
    },
    Source {
        spec: "rfc",
        version: "7617",
        file: "rfc/rfc7617.txt",
        prefix: "rfc7617",
        format: Format::RfcText,
    },
    Source {
        spec: "rfc",
        version: "9110",
        file: "rfc/rfc9110.xml",
        prefix: "rfc9110",
        format: Format::RfcXml,
    },
    Source {
        spec: "json-rpc",
        version: "2.0",
        file: "jsonrpc/2.0.html",
        prefix: "jsonrpc-2.0",
        format: Format::Html,
    },
];

/// The text a file under `conformance/specs/` is.
pub fn by_file(file: &str) -> Option<&'static Source> {
    SOURCES.iter().find(|source| source.file == file)
}
