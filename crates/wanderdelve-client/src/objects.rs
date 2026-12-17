//! The placed objects play can use, as the server says them: those for your quests, the quests'
//! own objects you see, and the readable ones; an object showing you its quests; and the readable
//! you're reading. The nearest in reach gets a button (objects_view.rs). What's drawn only for you
//! comes from here too (`shown`, `out`).

use wanderdelve_ground::ObjectPlacement;
use wanderdelve_protocol::messages::{
    DialogueFromServer, GatherNode, NpcQuest, PoolObject, QuestObject, ReadTextFromServer, ReadableSpot,
    ServerMessage,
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
    /// The object showing you its quests.
    pub open: Option<DialogueFromServer>,
    /// What you're reading, and the page you're on.
    pub reading: Option<ReadTextFromServer>,
    pub page: usize,
}

/// Something in reach to use or read: what its button says, and the key `useObject` names it by.
#[derive(Debug, Clone, PartialEq)]
pub struct InReach {
    pub words: String,
    pub key: String,
}

impl Objects {
    pub fn hear(&mut self, message: &ServerMessage) {
        match message {
            ServerMessage::QuestObjects(m) => {
                self.quest = m.objects.clone();
                self.pooled = m.pooled.clone();
            }
            ServerMessage::Readables(m) => self.readables = m.readables.clone(),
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

    /// The nearest thing within its reach of `at` to use or read, if any.
    pub fn in_reach(&self, at: [f64; 3]) -> Option<InReach> {
        let gap = |p: [f64; 2]| (p[0] - at[0]).hypot(p[1] - at[2]);
        // An object's label says what using it does, as "Pick a herb"; one with none is named by
        // its kind.
        let quest = self.quest.iter().map(|o| {
            let kind = crate::records::kind_words(&o.r#type);
            let words = if !o.label.is_empty() {
                o.label.clone()
            } else if o.quests.is_empty() {
                format!("Use {kind}")
            } else {
                format!("Open {kind}")
            };
            let reach = if o.reach > 0.0 { o.reach } else { USE_REACH_FT };
            (gap(o.at), reach, words, o.key.clone())
        });
        let pooled = self.pooled.iter().map(|o| {
            let words = format!("Use {}", crate::records::kind_words(&o.r#type));
            (gap(o.at), USE_REACH_FT, words, o.key.clone())
        });
        let readables = self
            .readables
            .iter()
            .map(|r| (gap(r.at), USE_REACH_FT, "Read".to_string(), r.key.clone()));
        quest
            .chain(pooled)
            .chain(readables)
            .filter(|(gap, reach, _, _)| gap <= reach)
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, _, words, key)| InReach { words, key })
    }
}

impl Objects {
    /// The objects drawn only for you: your quests' own, and `nodes`, the gathering nodes near
    /// you, but for those farther off than you'd see them.
    pub fn shown(&self, nodes: &[GatherNode]) -> Vec<ObjectPlacement> {
        let placed = |kind: &str, at: [f64; 2], y: Option<f64>| ObjectPlacement {
            kind: kind.into(),
            x: at[0],
            z: at[1],
            absolute: y.is_some(),
            y: y.unwrap_or(0.0),
            ..Default::default()
        };
        let pooled = self.pooled.iter().map(|o| ObjectPlacement {
            yaw: o.yaw,
            scale: if o.scale > 0.0 { o.scale } else { 1.0 },
            settings: (!o.colors.is_null()).then(|| serde_json::json!({ "colors": o.colors }).to_string()),
            ..placed(&o.r#type, o.at, o.y)
        });
        let nodes = nodes.iter().filter(|n| !n.revealed).map(|n| ObjectPlacement {
            yaw: node_yaw(n.at),
            scale: NODE_SCALE,
            ..placed(&n.r#type, n.at, n.y)
        });
        pooled.chain(nodes).collect()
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
