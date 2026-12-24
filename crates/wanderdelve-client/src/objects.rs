//! The placed objects play can use, as the server says them: those for your quests, the quests'
//! own objects you see, and the readable ones; an object showing you its quests; and the readable
//! you're reading. A right-click uses them (clickables.rs). What's drawn only for you comes from
//! here too (`shown`, `out`).

use std::collections::BTreeSet;

use wanderdelve_ground::ObjectPlacement;
use wanderdelve_protocol::messages::{
    DialogueFromServer, GatherNode, LadderSpot, NpcQuest, PoolObject, QuestObject, ReadTextFromServer,
    ReadableSpot, ServerMessage,
};
use wanderdelve_render::objects::yours::Out;

/// How near an object's middle you have to be to use or read one with no reach of its own, in
/// feet.
pub const USE_REACH_FT: f64 = 15.0;

/// How much bigger than its kind a gathering node's drawn, so it stands out.
const NODE_SCALE: f64 = 1.6;

#[derive(Debug, Default)]
pub struct Objects {
    pub quest: Vec<QuestObject>,
    pub pooled: Vec<PoolObject>,
    pub readables: Vec<ReadableSpot>,
    pub ladders: Vec<LadderSpot>,
    /// Who's climbing one.
    pub climbs: crate::climbs::Climbs,
    /// The character flags you have, which placed objects can be there for or not.
    pub flags: BTreeSet<String>,
    /// The object showing you its quests.
    pub open: Option<DialogueFromServer>,
    /// What you're reading, and the page you're on.
    pub reading: Option<ReadTextFromServer>,
    pub page: usize,
}

impl Objects {
    pub fn hear(&mut self, message: &ServerMessage) {
        match message {
            ServerMessage::QuestObjects(m) => {
                self.quest = m.objects.clone();
                self.pooled = m.pooled.clone();
            }
            // Entering, you have none till the server says.
            ServerMessage::Welcome(_) => self.flags.clear(),
            ServerMessage::Flags(m) => self.flags = m.flags.iter().cloned().collect(),
            ServerMessage::Readables(m) => self.readables = m.readables.clone(),
            ServerMessage::Ladders(m) => self.ladders = m.ladders.clone(),
            ServerMessage::Dialogue(m) if !m.object.is_empty() => self.open = Some(m.clone()),
            ServerMessage::DialogueEnd(m) if m.npc == 0 => self.open = None,
            ServerMessage::ReadText(m) => {
                self.reading = Some(m.clone());
                self.page = 0;
            }
            _ => {}
        }
    }

    /// The quests the object you've opened has for you.
    pub fn open_quests(&self) -> &[NpcQuest] {
        self.open.as_ref().map_or(&[], |o| o.quests.as_slice())
    }
}

/// What using `o` does: what its label says, as "Pick a herb", or one with none is named by its
/// kind.
pub fn use_words(o: &QuestObject) -> String {
    if !o.label.is_empty() {
        return o.label.clone();
    }
    let kind = crate::records::kind_words(&o.r#type);
    let does = if o.quests.is_empty() { "Use" } else { "Open" };
    format!("{does} {kind}")
}

impl Objects {
    /// The objects drawn only for you: your quests' own, and `nodes`, the gathering nodes near
    /// you.
    pub fn shown(&self, nodes: &[GatherNode]) -> Vec<ObjectPlacement> {
        let nodes = nodes.iter().map(node_placement);
        self.pooled.iter().map(pooled_placement).chain(nodes).collect()
    }

    /// The placed objects drawn with their light out, till you've used them.
    pub fn out(&self) -> Vec<Out> {
        self.quest
            .iter()
            .filter(|o| o.unlit)
            .map(|o| (o.r#type.clone(), o.at))
            .collect()
    }
}

/// An object of `kind` at `at`, at height `y` or on what's under it.
fn placement(kind: &str, at: [f64; 2], y: Option<f64>) -> ObjectPlacement {
    ObjectPlacement {
        kind: kind.into(),
        x: at[0],
        z: at[1],
        absolute: y.is_some(),
        y: y.unwrap_or(0.0),
        ..Default::default()
    }
}

/// One of your quests' own objects, as it's drawn.
pub fn pooled_placement(o: &PoolObject) -> ObjectPlacement {
    ObjectPlacement {
        yaw: o.yaw,
        scale: if o.scale > 0.0 { o.scale } else { 1.0 },
        settings: (!o.colors.is_null()).then(|| serde_json::json!({ "colors": o.colors }).to_string()),
        ..placement(&o.r#type, o.at, o.y)
    }
}

/// A gathering node, as it's drawn.
pub fn node_placement(n: &GatherNode) -> ObjectPlacement {
    ObjectPlacement {
        yaw: node_yaw(n.at),
        scale: NODE_SCALE,
        ..placement(&n.r#type, n.at, n.y)
    }
}

/// How a node at `at` is turned, radians: any way round, the same every time.
fn node_yaw([x, z]: [f64; 2]) -> f64 {
    let n = (x * 12.9898 + z * 78.233).sin() * 43758.5453;
    (n - n.floor()) * std::f64::consts::TAU
}

/// A block of a readable's page: a heading, 1 to 3, or a paragraph's lines.
#[derive(Debug, Clone, PartialEq)]
pub enum Block {
    Heading(u8, String),
    Paragraph(Vec<String>),
}

/// The pages of a readable's text, the small Markdown readables use: a line of just `---` goes
/// between pages, `#` to `###` start headings, a blank line ends a paragraph and a single line
/// break stays one. Strong markers are dropped. Pages with nothing on them are left out.
pub fn pages_of(text: &str) -> Vec<Vec<Block>> {
    let mut pages = Vec::new();
    let mut page: Vec<Block> = Vec::new();
    let mut lines: Vec<String> = Vec::new();
    let end_paragraph = |page: &mut Vec<Block>, lines: &mut Vec<String>| {
        if !lines.is_empty() {
            page.push(Block::Paragraph(std::mem::take(lines)));
        }
    };
    for line in text.lines() {
        let trimmed = line.trim();
        if trimmed == "---" {
            end_paragraph(&mut page, &mut lines);
            if !page.is_empty() {
                pages.push(std::mem::take(&mut page));
            }
            continue;
        }
        if trimmed.is_empty() {
            end_paragraph(&mut page, &mut lines);
            continue;
        }
        let hashes = trimmed.chars().take_while(|c| *c == '#').count();
        if (1..=3).contains(&hashes) && trimmed[hashes..].starts_with(' ') {
            end_paragraph(&mut page, &mut lines);
            page.push(Block::Heading(hashes as u8, words_of(trimmed[hashes..].trim())));
            continue;
        }
        lines.push(words_of(trimmed));
    }
    end_paragraph(&mut page, &mut lines);
    if !page.is_empty() {
        pages.push(page);
    }
    pages
}

fn words_of(line: &str) -> String {
    line.replace("**", "")
}
