//! Where it goes. No address stands in the code: whoever builds a Dardo to publish it names one.

use std::time::Duration;

use dardo_http::Http;
use futures_util::FutureExt;
use futures_util::future::LocalBoxFuture;
use serde_json::json;

use crate::letter::{Letter, Letterbox};

/// Nobody waits for it for longer, and a Mac that sleeps does not come back to it.
const PATIENCE: Duration = Duration::from_secs(10);

pub struct Place {
    http: Http,
    url: String,
    /// Of our project there. It can only add to it, so whoever finds it can read nothing.
    key: String,
}

impl Place {
    /// `url`, `key`: what the build was given (`option_env!`). `None`: it was given none, as a
    /// build of their own, or an address where somebody on the way could read along.
    pub fn of(http: Http, url: &str, key: &str) -> Option<Place> {
        let [url, key] = [url, key].map(|text| text.trim().to_owned());
        (url.starts_with("https://") && !key.is_empty()).then_some(Place { http, url, key })
    }

    /// A server of a test on this computer.
    #[cfg(any(test, feature = "testing"))]
    pub fn at(http: Http, url: String) -> Place {
        let key = "key".to_owned();
        Place { http, url, key }
    }
}

impl Letterbox for Place {
    fn post(&self, letters: Vec<Letter>) -> LocalBoxFuture<'static, Result<(), String>> {
        let (http, url) = (self.http.clone(), self.url.clone());
        let body = json!({"api_key": self.key, "batch": letters});
        async move {
            let request = http.post(&url).json(&body).timeout(PATIENCE);
            let answer = http.send(request).await.map_err(|why| why.to_string())?;
            // Who only names another address has not taken it.
            let is_there = answer.status().is_success();
            is_there.then_some(()).ok_or_else(|| "nobody takes it there".to_owned())
        }
        .boxed_local()
    }
}

#[cfg(test)]
mod tests {
    use std::time::SystemTime;

    use dardo_http::testing::{Answer, Received, StubServer};
    use serde_json::Value;

    use super::*;
    use crate::consent::{Consent, Number};
    use crate::event::About;
    use crate::lists::System;
    use crate::sentence::Sentence;
    use crate::usage::Usage;
    use crate::version::Version;

    fn at(server: &StubServer) -> Place {
        Place::at(Http::new(), server.url("/batch/"))
    }

    fn sentence(words: &str) -> Letter {
        Sentence::of(words).unwrap().letter(Number::random().unwrap())
    }

    /// Nothing of theirs goes along above it either, such as the languages that they read.
    fn is_bare(request: &Received) {
        let ours = ["accept", "content-length", "content-type", "host", "user-agent"];
        let others: Vec<&str> = request.names().filter(|name| !ours.contains(name)).collect();
        assert_eq!(others, [""; 0], "what is this, and why does it go out?");
        assert_eq!(request.header("user-agent"), Some("dardo"));
    }

    #[test]
    fn a_build_that_was_given_no_address_has_nobody_to_tell() {
        for (url, key) in [
            ("", ""),
            (" ", "key"),
            ("https://makers.example/batch/", " "),
            // Whoever is on the way could read it.
            ("http://makers.example/batch/", "key"),
            ("makers.example", "key"),
        ] {
            assert!(Place::of(Http::new(), url, key).is_none(), "{url:?} {key:?}");
        }
        assert!(Place::of(Http::new(), " https://makers.example/batch/\n", "key").is_some());
    }

    #[tokio::test]
    async fn their_sentence_arrives_letter_for_letter_and_nothing_beside_it() {
        let server = StubServer::start([Answer::ok(r#"{"status": "Ok"}"#)]);
        let said = "La flecha «no» se ve, y Dardo dice \"hola\"";
        assert_eq!(at(&server).post(vec![sentence(said)]).await, Ok(()));
        let received = server.requests();
        let [request] = &received[..] else {
            panic!("{received:?}");
        };
        assert_eq!((request.method.as_str(), request.path.as_str()), ("POST", "/batch/"));
        let number = request.json()["batch"][0]["distinct_id"].clone();
        let whole = json!({
            "api_key": "key",
            "batch": [{
                "event": "sentence",
                "distinct_id": number,
                "properties": {"words": said, "$geoip_disable": true, "$process_person_profile": false},
            }],
        });
        assert_eq!(request.json(), whole);
        is_bare(request);
    }

    #[tokio::test]
    async fn after_a_yes_all_that_waits_goes_out_in_one_go() {
        let server = StubServer::start([Answer::ok("{}")]);
        let about = About {
            version: Version::of("0.6.1").unwrap(),
            system: System::Mac,
            system_version: Version::of("27.0"),
        };
        let mut usage = Usage::new(about, true, vec![]);
        let now = SystemTime::now();
        let mut said = usage.answer(true, now).unwrap();
        usage.runs(said, now);
        let batch = usage.batch(&mut said, now).unwrap();
        let Consent::Yes(number, _) = said else {
            panic!("they said yes")
        };
        usage.goes_out(&batch, now);
        assert_eq!(at(&server).post(batch.letters().to_vec()).await, Ok(()));
        let received = server.requests();
        let [request] = &received[..] else {
            panic!("{received:?}");
        };
        let day = json!({
            "event": "day",
            "distinct_id": number.to_string(),
            "properties": {
                "$geoip_disable": true,
                "$process_person_profile": false,
                "system": "macos",
                "system_version": "27.0.0",
                "version": "0.6.1",
            },
        });
        assert_eq!(request.json(), json!({"api_key": "key", "batch": [day]}));
        is_bare(request);
        // What they can read of it is what arrived.
        let read: Vec<Value> = usage.sent().iter().map(|sent| sent.letter.clone()).collect();
        assert_eq!(read, [day]);
        // And after a no there is nothing more to post.
        let mut said = usage.answer(false, now).unwrap();
        usage.runs(said, now);
        assert_eq!((usage.batch(&mut said, now), said), (None, Consent::No));
    }

    #[tokio::test]
    async fn what_does_not_arrive_says_why() {
        let refused = StubServer::start([Answer::status(401, "no such project")]);
        assert!(at(&refused).post(vec![sentence("one")]).await.is_err());
        let nobody = StubServer::start([]);
        assert!(at(&nobody).post(vec![sentence("one")]).await.is_err());
        // It does not go on to where somebody sends it.
        let elsewhere = StubServer::start([Answer::ok("{}")]);
        let moved = Answer::status(307, "").header("location", &elsewhere.url("/batch/"));
        let moved = StubServer::start([moved]);
        assert!(at(&moved).post(vec![sentence("one")]).await.is_err());
        assert!(elsewhere.requests().is_empty());
    }
}
