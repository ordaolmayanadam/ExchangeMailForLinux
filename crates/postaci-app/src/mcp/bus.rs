//! The running Postacı's calendar over the session bus.

use super::tools::{CalendarSource, Refusal};
use crate::desktop::calendar_dbus::{name, CalendarBusProxy};
use postaci_core::calendar_share::ShareError;
use std::time::Duration;
use tokio::sync::Mutex;
use zbus::proxy::CacheProperties;

/// A little more than Postacı itself waits for Exchange.
const WAIT: Duration = Duration::from_secs(30);

pub struct BusCalendar {
    name: &'static str,
    /// Connected by the first question, so an agent can start this before the desktop is ready.
    connection: Mutex<Option<zbus::Connection>>,
}

impl BusCalendar {
    pub fn new(demo: bool) -> BusCalendar {
        BusCalendar { name: name(demo), connection: Mutex::default() }
    }

    /// The calendar under its name: whoever has it at each question, also after Postacı was started again.
    async fn proxy(&self) -> Result<CalendarBusProxy<'static>, Refusal> {
        let mut kept = self.connection.lock().await;
        let connection = match &*kept {
            Some(connection) => connection.clone(),
            None => {
                let connected = async { zbus::connection::Builder::session()?.method_timeout(WAIT).build().await };
                let connection = connected.await.map_err(|_: zbus::Error| Refusal::NoBus)?;
                kept.insert(connection).clone()
            }
        };
        let proxy = async { CalendarBusProxy::builder(&connection).destination(self.name)?.cache_properties(CacheProperties::No).build().await };
        proxy.await.map_err(|e: zbus::Error| refusal(&e))
    }

    /// A broken connection is not used again: the next question makes a new one.
    async fn answered<T>(&self, answer: zbus::Result<T>) -> Result<T, Refusal> {
        match answer {
            Ok(answer) => Ok(answer),
            Err(e) => {
                if matches!(&e, zbus::Error::InputOutput(io) if io.kind() != std::io::ErrorKind::TimedOut) {
                    *self.connection.lock().await = None;
                }
                Err(refusal(&e))
            }
        }
    }
}

impl CalendarSource for BusCalendar {
    async fn agents_allowed(&self) -> Result<bool, Refusal> {
        let answer = self.proxy().await?.agents_allowed().await;
        self.answered(answer).await
    }

    async fn list(&self, start: &str, end: &str) -> Result<String, Refusal> {
        let answer = self.proxy().await?.list_events(start, end).await;
        self.answered(answer).await
    }

    async fn detail(&self, id: &str) -> Result<String, Refusal> {
        let answer = self.proxy().await?.get_event(id).await;
        self.answered(answer).await
    }
}

/// What an error of the bus means here, by its name.
fn refusal(e: &zbus::Error) -> Refusal {
    use zbus::fdo::Error;
    match e {
        zbus::Error::FDO(e) if matches!(**e, Error::ServiceUnknown(_) | Error::NameHasNoOwner(_)) => Refusal::NotRunning,
        zbus::Error::MethodError(name, _, _) => {
            let name = name.as_str();
            if name.ends_with(".ServiceUnknown") || name.ends_with(".NameHasNoOwner") {
                return Refusal::NotRunning;
            }
            let ours = name.strip_prefix("io.github.ordaolmayanadam.Postaci.Error.");
            ShareError::ALL.into_iter().find(|e| Some(e.name()) == ours).map_or(Refusal::NoAnswer, Refusal::Share)
        }
        _ => Refusal::NoAnswer,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::desktop::calendar_dbus::tests::{bus, one_event, share, DAY};
    use crate::desktop::calendar_dbus::Hub;
    use postaci_core::model::Model;
    use postaci_core::preferences::UserPreferences;
    use postaci_ews::fake::FakeEwsServer;

    #[tokio::test]
    async fn the_running_apps_answers_and_refusals_cross_the_bus() {
        let server = FakeEwsServer::new();
        server.on("FindItem", &one_event());
        let hub = Hub::default();
        let (_app, proxy) = bus(&hub).await;
        let calendar = BusCalendar { name: name(false), connection: Mutex::new(Some(proxy.inner().connection().clone())) };
        assert_eq!(calendar.agents_allowed().await, Ok(false));
        hub.follow(Model::new(UserPreferences { share_calendar_agents: true, ..UserPreferences::default() }));
        assert_eq!(calendar.agents_allowed().await, Ok(true));
        assert_eq!(calendar.list(DAY.0, DAY.1).await, Err(Refusal::Share(ShareError::SignedOut)));
        let _attached = hub.attach(share(&server, true), tokio::sync::mpsc::unbounded_channel().0);
        assert!(calendar.list(DAY.0, DAY.1).await.unwrap().contains("Planlama"));
        assert_eq!(calendar.detail("AN-EMAIL").await, Err(Refusal::Share(ShareError::NotFound)));
        assert_eq!(calendar.list(DAY.1, DAY.0).await, Err(Refusal::Share(ShareError::InvalidRange)));
    }

    #[test]
    fn a_name_nobody_has_means_postaci_is_closed() {
        use zbus::fdo::Error;
        let refusal_of = |e: Error| refusal(&zbus::Error::FDO(Box::new(e)));
        assert_eq!(refusal_of(Error::ServiceUnknown("x".into())), Refusal::NotRunning);
        assert_eq!(refusal_of(Error::NameHasNoOwner("x".into())), Refusal::NotRunning);
        // An app from before the calendar was shared.
        assert_eq!(refusal_of(Error::UnknownObject("x".into())), Refusal::NoAnswer);
    }
}
