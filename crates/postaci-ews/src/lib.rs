//! Exchange Web Services client for on-premises Exchange (2016, 2019, SE), ported from the Windows
//! version's `ExchangeMail.Core/Ews`. Raw SOAP; no UI or localisation here.

pub mod model;
pub mod ops;
pub mod xml;
pub mod autodiscover;
pub mod client;
pub mod error;
pub mod http;
#[cfg(any(test, feature = "fake"))]
pub mod fake;
pub mod transport;
pub mod tz;

pub use client::{ClientOptions, EwsClient};
pub use error::{EwsError, InputProblem, Unreachable};
pub use transport::{HttpRequest, HttpResponse, StreamingResponse, Transport, TransportError};
