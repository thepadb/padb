use super::simple_placed::simple_placed;

simple_placed!(
    MeetAndGreet,
    MeetAndGreetNameHistory,
    MeetAndGreetStatusHistory,
    meet_and_greet_id,
    MeetAndGreetSave,
    MeetAndGreetSaveResult,
    MeetAndGreetChanges,
    meet_and_greet,
    MeetAndGreetResource,
    from_meet_and_greet,
    "Meet & Greet",
    "meet_and_greet"
);

impl MeetAndGreet {
    pub(crate) async fn save_as_system(
        target: Option<laravel::str::Uuid>,
        edit: MeetAndGreetSave,
    ) -> laravel::Result<MeetAndGreetSaveResult> {
        super::placed::save_as_system(target, edit).await
    }
}
