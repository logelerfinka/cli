use std::time::{SystemTime, UNIX_EPOCH};

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use ed25519_dalek::{Signature, Signer, SigningKey};
use reqwest::blocking::{Client, RequestBuilder, Response};
use reqwest::{Method, StatusCode};
use serde::de::DeserializeOwned;
use serde_json::Value;
use sha2::{Digest, Sha256};

/// Client of the Logeler Finka API that signs each request with the administrator key.
pub struct Api {
    base: String,
    key: Option<SigningKey>,
    http: Client,
}

/// Builds the message signed for a request, which the server rebuilds to verify the signature.
///
/// # Arguments
/// * `method` - The HTTP method of the request
/// * `path` - The path and query of the request
/// * `timestamp` - The timestamp of the request, in milliseconds since the epoch
/// * `body` - The raw JSON body of the request, empty when there is none
///
/// # Returns
/// The method, path, timestamp and SHA-256 of the body, one per line.
pub fn signed_message(method: &str, path: &str, timestamp: &str, body: &str) -> String {
    let digest: String = Sha256::digest(body.as_bytes()).iter().map(|byte: &u8| format!("{byte:02x}")).collect();

    format!("{method}\n{path}\n{timestamp}\n{digest}")
}

impl Api {
    /// Creates a client for the API.
    ///
    /// # Arguments
    /// * `base` - The base URL of the API
    /// * `key` - The private key to sign requests with, if any
    ///
    /// # Returns
    /// The client.
    pub fn new(base: &str, key: Option<SigningKey>) -> Api {
        Api {
            base: base.trim_end_matches('/').to_string(),
            key,
            http: Client::new(),
        }
    }

    /// Sends a request to a path of the API.
    ///
    /// # Arguments
    /// * `method` - The HTTP method
    /// * `path` - The path after `/v1`
    /// * `body` - The JSON body, if any
    ///
    /// # Returns
    /// The `data` of the response, or the error message to show.
    pub fn request(&self, method: Method, path: &str, body: Option<Value>) -> Result<Value, String> {
        let path: String = format!("/v1{path}");
        let body: String = body.map(|value: Value| value.to_string()).unwrap_or_default();
        let mut request: RequestBuilder = self.http.request(method.clone(), format!("{}{path}", self.base));

        if let Some(key) = &self.key {
            let timestamp: String = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map_err(|err| err.to_string())?
                .as_millis()
                .to_string();
            let signature: Signature = key.sign(signed_message(method.as_str(), &path, &timestamp, &body).as_bytes());

            request = request
                .header("Authorization", format!("Signature {}", STANDARD.encode(signature.to_bytes())))
                .header("X-Timestamp", timestamp);
        }
        if !body.is_empty() {
            request = request.header("Content-Type", "application/json").body(body);
        }

        let response: Response = request
            .send()
            .map_err(|err| format!("Impossible de joindre le serveur ({}) : {err}", self.base))?;
        let status: StatusCode = response.status();
        let text: String = response.text().unwrap_or_default();
        let json: Value = serde_json::from_str(&text).unwrap_or(Value::Null);

        if status.is_success() {
            return Ok(json.get("data").cloned().unwrap_or(Value::Null));
        }
        if status == StatusCode::UNAUTHORIZED {
            return Err(
                "Le serveur refuse la signature : vérifie que ADMINISTRATOR_PUBLIC_KEY correspond à `logelerfinka key` et que l'horloge du PC est à l'heure."
                    .to_string(),
            );
        }

        let message: &str = json.get("message").and_then(Value::as_str).unwrap_or(&text);
        Err(format!("Erreur {} : {message}", status.as_u16()))
    }

    /// Sends a request to a path of the API and decodes the `data` of the response.
    ///
    /// # Arguments
    /// * `method` - The HTTP method
    /// * `path` - The path after `/v1`
    /// * `body` - The JSON body, if any
    ///
    /// # Returns
    /// The decoded `data`, or the error message to show.
    pub fn fetch<T: DeserializeOwned>(&self, method: Method, path: &str, body: Option<Value>) -> Result<T, String> {
        let data: Value = self.request(method, path, body)?;

        serde_json::from_value(data).map_err(|err| format!("Réponse inattendue du serveur : {err}"))
    }

    /// Uploads a file to a presigned object storage URL.
    ///
    /// # Arguments
    /// * `url` - The presigned URL
    /// * `mimetype` - The MIME type the URL was signed for
    /// * `bytes` - The content of the file
    ///
    /// # Returns
    /// Nothing, or the error message to show.
    pub fn upload(&self, url: &str, mimetype: &str, bytes: Vec<u8>) -> Result<(), String> {
        let response: Response = self
            .http
            .put(url)
            .header("Content-Type", mimetype)
            .body(bytes)
            .send()
            .map_err(|err| err.to_string())?;

        if !response.status().is_success() {
            return Err(format!("Erreur {} du stockage", response.status().as_u16()));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn signed_message_matches_the_server_format() {
        let message: String = signed_message("POST", "/v1/archives", "1700000000000", "{\"a\":1}");

        assert_eq!(
            message,
            "POST\n/v1/archives\n1700000000000\n015abd7f5cc57a2dd94b7590f04ad8084273905ee33ec5cebeae62276a97f862"
        );
    }
}
