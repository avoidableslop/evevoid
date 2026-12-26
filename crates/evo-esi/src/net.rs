//! The real socket: ureq, with rustls and the web's root certificates bundled in, so nothing depends on what the machine has installed.

use std::time::Duration;

use crate::client::{Reply, Transport, USER_AGENT};
use crate::date::parse_http_date;

pub struct Ureq {
    agent: ureq::Agent,
}

impl Default for Ureq {
    fn default() -> Self {
        Self::new()
    }
}

impl Ureq {
    pub fn new() -> Ureq {
        let agent: ureq::Agent = ureq::Agent::config_builder()
            .user_agent(USER_AGENT)
            .timeout_global(Some(Duration::from_secs(20)))
            // a 4xx or 5xx is an answer to read, not a failure of the call
            .http_status_as_error(false)
            // ESI does not redirect these routes: one that does is not the ESI we mean
            .max_redirects(0)
            .build()
            .into();
        Ureq { agent }
    }
}

fn header<'a>(r: &'a ureq::http::Response<ureq::Body>, name: &str) -> Option<&'a str> {
    r.headers().get(name).and_then(|v| v.to_str().ok())
}

fn read(mut resp: ureq::http::Response<ureq::Body>) -> Result<Reply, String> {
    let reply = Reply {
        status: resp.status().as_u16(),
        etag: header(&resp, "etag").map(str::to_string),
        expires: header(&resp, "expires").and_then(parse_http_date),
        retry_after: header(&resp, "retry-after").and_then(|v| v.trim().parse().ok()),
        error_limit_remain: header(&resp, "x-esi-error-limit-remain").and_then(|v| v.trim().parse().ok()),
        error_limit_reset: header(&resp, "x-esi-error-limit-reset").and_then(|v| v.trim().parse().ok()),
        body: String::new(),
    };
    let body = resp.body_mut().read_to_string().map_err(|e| e.to_string())?;
    Ok(Reply { body, ..reply })
}

impl Transport for Ureq {
    fn get(&self, url: &str, if_none_match: Option<&str>) -> Result<Reply, String> {
        let mut req = self.agent.get(url).header("Accept", "application/json");
        if let Some(e) = if_none_match {
            req = req.header("If-None-Match", e);
        }
        read(req.call().map_err(|e| e.to_string())?)
    }

    fn post(&self, url: &str, body: &str) -> Result<Reply, String> {
        let req = self.agent.post(url).header("Accept", "application/json").header("Content-Type", "application/json");
        read(req.send(body).map_err(|e| e.to_string())?)
    }
}
