mod support;

use dicta_core::ports::{
    AudioSource, HistoryRepository, HotkeyListener, SessionObserver, SettingsRepository,
    TextInserter, Transcriber,
};
use support::{
    ChannelObserver, FakeAudioSource, FakeHotkeyListener, FakeTextInserter, FakeTranscriber,
    InMemoryHistoryRepository, InMemorySettingsRepository,
};

#[test]
fn rnf09_fakes_implement_every_port() {
    let (observer, _events) = ChannelObserver::new();

    let _audio: Box<dyn AudioSource> = Box::new(FakeAudioSource::new());
    let _transcriber: Box<dyn Transcriber> = Box::new(FakeTranscriber::returning("hola"));
    let _inserter: Box<dyn TextInserter> = Box::new(FakeTextInserter::new());
    let _hotkeys: Box<dyn HotkeyListener> = Box::new(FakeHotkeyListener::new());
    let _settings: Box<dyn SettingsRepository> = Box::new(InMemorySettingsRepository::default());
    let _history: Box<dyn HistoryRepository> = Box::new(InMemoryHistoryRepository::new());
    let _observer: Box<dyn SessionObserver> = Box::new(observer);
}
