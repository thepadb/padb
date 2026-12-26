use super::simple_placed::simple_placed_api;

simple_placed_api!(
    MeetAndGreet,
    MeetAndGreetPath,
    ListMeetAndGreetsQuery,
    MeetAndGreetRemoved,
    MeetAndGreetPageResource,
    MeetAndGreetResource,
    current_meet_and_greet,
    list_meet_and_greets,
    meet_and_greet,
    meet_and_greet,
    "Meet & Greet"
);
