mod billing;

use laravel::event::Event;

pub use billing::{ServerCancelled, ServerSuspended, ServerTerminated, ServerUnsuspended};

#[derive(Event)]
pub struct ExampleEvent {
    pub id: u64,
}
