use wanderdelve_protocol::messages::{
    AllyRow, ClientMessage, DismissFromClient, FriendRow, PartyFromServer, PartyInviteFromServer,
    PartyMember, ServerMessage,
};

use crate::social::{
    Social, ally_where, can_invite, dismissal, friend_where, invite_line, loot_command, loot_words,
    member_actions, member_line, sorted_allies, time_ago,
};

fn ally(name: &str, online: bool) -> AllyRow {
    AllyRow {
        name: name.into(),
        online,
        ..Default::default()
    }
}

fn party() -> PartyFromServer {
    let member = |id, name: &str, online| PartyMember {
        id,
        name: name.into(),
        online,
        ..PartyMember::default()
    };
    PartyFromServer {
        leader: 1,
        members: vec![
            member(1, "Nev", true),
            member(2, "Ada", true),
            member(3, "Bob", false),
        ],
        ..Default::default()
    }
}

#[test]
fn allies_list_online_first_then_by_name_and_say_where_they_are() {
    let sorted = sorted_allies(&[ally("Cy", false), ally("Bob", true), ally("Ada", false)]);
    let names: Vec<_> = sorted.iter().map(|a| a.name.as_str()).collect();
    assert_eq!(names, ["Bob", "Ada", "Cy"]);

    assert_eq!(ally_where(&ally("Ada", false)), "offline");
    let on = AllyRow {
        level: 7,
        class: "Knight".into(),
        world: "Emberwake".into(),
        zone: "Ashfield".into(),
        ..ally("Ada", true)
    };
    assert_eq!(ally_where(&on), "Level 7 Knight, in Emberwake, Ashfield");
    assert_eq!(ally_where(&ally("Ada", true)), "");
}

#[test]
fn friends_say_who_they_play_or_when_they_were_last_on() {
    let friend = FriendRow {
        handle: "nev".into(),
        character: "Nev".into(),
        level: 3,
        zone: "Ashfield".into(),
        world: "Emberwake".into(),
        online: true,
        ..Default::default()
    };
    assert_eq!(friend_where(&friend, 0.0), "Nev, level 3, in Ashfield, Emberwake");
    let away = FriendRow {
        online: false,
        seen_at: "1970-01-01T00:00:00Z".into(),
        ..friend.clone()
    };
    assert_eq!(
        friend_where(&away, 7200.0),
        "last on 2 hours ago as Nev, level 3, in Ashfield, Emberwake"
    );
    let never = FriendRow {
        handle: "sam".into(),
        ..Default::default()
    };
    assert_eq!(friend_where(&never, 0.0), "hasn't played yet");
}

#[test]
fn how_long_ago_reads_in_minutes_hours_or_days() {
    assert_eq!(time_ago(30.0), "a minute ago");
    assert_eq!(time_ago(600.0), "10 minutes ago");
    assert_eq!(time_ago(3600.0), "an hour ago");
    assert_eq!(time_ago(86_400.0), "a day ago");
    assert_eq!(time_ago(3.0 * 86_400.0), "3 days ago");
}

#[test]
fn the_leader_promotes_and_kicks_and_anyone_leaves() {
    let party = party();
    let actions = |id: usize, you| member_actions(&party, &party.members[id], you);
    let lines = |a: Vec<(String, String)>| a.into_iter().map(|(_, line)| line).collect::<Vec<_>>();
    assert_eq!(lines(actions(1, 1)), ["/promote Ada", "/kick Ada"]);
    assert_eq!(lines(actions(2, 1)), ["/kick Bob"], "Bob's away, so can't lead");
    assert_eq!(lines(actions(0, 1)), ["/leave"]);
    assert!(actions(0, 2).is_empty(), "only the leader acts on others");
    assert_eq!(member_line(&party, &party.members[0], 1), "Nev (leader, you)");
    assert_eq!(member_line(&party, &party.members[2], 1), "Bob (away)");
    assert!(can_invite(None, 2));
    assert!(can_invite(Some(&party), 1));
    assert!(!can_invite(Some(&party), 2));
}

#[test]
fn loot_reads_as_its_rule_and_is_set_by_command() {
    let mut party = party();
    assert_eq!(
        loot_words(&party),
        "Group loot: round-robin, with need or greed rolls for uncommon and better."
    );
    party.loot = "free".into();
    assert_eq!(loot_words(&party), "Free-for-all: anyone takes anything.");
    assert_eq!(loot_command("group", "rare"), "/loot group rare");
    assert_eq!(loot_command("round", "rare"), "/loot round");
}

#[test]
fn an_invite_waits_till_it_runs_out_or_you_join_a_party() {
    let mut social = Social::default();
    let invite = ServerMessage::PartyInvite(PartyInviteFromServer {
        from: 2,
        name: "Ada".into(),
        seconds: 60.0,
    });
    social.hear(&invite, 10.0);
    assert_eq!(social.invite_at(20.0).map(|i| i.name.as_str()), Some("Ada"));
    assert_eq!(invite_line("Ada", 59.2), "Ada invites you to a party. (60 s)");
    assert!(social.invite_at(70.0).is_none());

    social.hear(&invite, 100.0);
    social.hear(&ServerMessage::Party(party()), 101.0);
    assert!(social.invite_at(102.0).is_none());
}

#[test]
fn the_leader_dismisses_a_hireling_which_is_tagged_and_cant_lead_or_be_kicked() {
    let mut party = party();
    party.members.push(PartyMember {
        id: 1 << 40,
        name: "Bram Hale".into(),
        online: true,
        hireling: true,
        ..PartyMember::default()
    });
    let bram = &party.members[3];
    assert_eq!(member_line(&party, bram, 1), "Bram Hale (hireling)");
    assert!(member_actions(&party, bram, 1).is_empty());
    let (text, message) = dismissal(&party, bram, 1).expect("the leader can dismiss");
    assert_eq!(text, "Dismiss Bram Hale");
    assert_eq!(message, ClientMessage::Dismiss(DismissFromClient { id: 1 << 40 }));
    assert!(dismissal(&party, bram, 2).is_none(), "only the leader");
    assert!(
        dismissal(&party, &party.members[1], 1).is_none(),
        "only a hireling"
    );
}
