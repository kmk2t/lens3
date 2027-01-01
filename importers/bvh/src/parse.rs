use miru3d_glb_writer::{Failure, room};

/// More than any body has, and few enough to draw
const JOINTS: usize = 20_000;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Axis {
    X,
    Y,
    Z,
}

#[derive(Debug, Default)]
pub struct Joint {
    pub name: String,
    /// Always before this one
    pub parent: Option<usize>,
    pub offset: [f32; 3],
    /// Whether it turns, or moves, and along which axis
    pub channels: Vec<(bool, Axis)>,
    /// Where the bones end that have no joint there
    pub ends: Vec<[f32; 3]>,
}

#[derive(Debug, Default)]
pub struct Motion {
    /// Seconds from one frame to the next
    pub step: f64,
    /// Frame by frame, in the order of the joints and of their channels
    pub values: Vec<f32>,
}

struct Words<'a>(&'a str);

impl<'a> Words<'a> {
    fn try_next(&mut self) -> Option<&'a str> {
        let text = self.0.trim_start();
        // A brace can stand next to a word.
        let end = match text.chars().next()? {
            '{' | '}' => 1,
            _ => text
                .find(|c: char| c.is_whitespace() || c == '{' || c == '}')
                .unwrap_or(text.len()),
        };
        let (word, rest) = text.split_at(end);
        self.0 = rest;
        Some(word)
    }

    fn next(&mut self) -> Result<&'a str, Failure> {
        self.try_next()
            .ok_or_else(|| Failure::truncated("the BVH ends too early"))
    }

    /// A name may have spaces.
    fn name(&mut self) -> &'a str {
        let end = self.0.find(['\n', '\r', '{']).unwrap_or(self.0.len());
        let (name, rest) = self.0.split_at(end);
        self.0 = rest;
        name.trim()
    }

    fn number(&mut self) -> Result<f32, Failure> {
        let word = self.next()?;
        match word.parse::<f32>() {
            Ok(v) if v.is_finite() => Ok(v),
            _ => Err(Failure::broken(format!("{word:?} is not a number"))),
        }
    }

    fn count(&mut self) -> Result<usize, Failure> {
        let word = self.next()?;
        word.parse()
            .map_err(|_| Failure::broken(format!("{word:?} is not a count")))
    }

    fn expect(&mut self, wanted: &str) -> Result<(), Failure> {
        let word = self.next()?;
        if word.eq_ignore_ascii_case(wanted) {
            return Ok(());
        }
        Err(Failure::broken(format!("{word:?} instead of {wanted:?}")))
    }
}

pub fn read(text: &str) -> Result<(Vec<Joint>, Motion), Failure> {
    let mut words = Words(text.trim_start_matches('\u{feff}'));
    if !(words.try_next()).is_some_and(|w| w.eq_ignore_ascii_case("HIERARCHY")) {
        return Err(Failure::format("a BVH starts with HIERARCHY"));
    }
    let mut joints: Vec<Joint> = vec![];
    // The joints that are open, the last one innermost
    let mut open: Vec<usize> = vec![];
    loop {
        let word = words.next()?;
        let inside = open.last().copied();
        match (word.to_ascii_uppercase().as_str(), inside) {
            ("ROOT", None) | ("JOINT", Some(_)) => {
                if joints.len() == JOINTS {
                    return Err(Failure::too_large("the BVH has too many joints"));
                }
                joints.push(Joint {
                    name: words.name().into(),
                    parent: inside,
                    ..Joint::default()
                });
                words.expect("{")?;
                open.push(joints.len() - 1);
            }
            ("OFFSET", Some(i)) => joints[i].offset = offset(&mut words)?,
            ("CHANNELS", Some(i)) => {
                for _ in 0..words.count()? {
                    let channel = channel(words.next()?)?;
                    joints[i].channels.push(channel);
                }
            }
            ("END", Some(i)) => {
                // "End Site"
                words.name();
                words.expect("{")?;
                words.expect("OFFSET")?;
                let end = offset(&mut words)?;
                joints[i].ends.push(end);
                words.expect("}")?;
            }
            ("}", Some(_)) => {
                open.pop();
            }
            ("MOTION", None) => break,
            _ => return Err(Failure::broken(format!("{word:?} is not expected here"))),
        }
    }
    let width = joints.iter().map(|j| j.channels.len()).sum();
    Ok((joints, motion(&mut words, width)?))
}

fn offset(words: &mut Words) -> Result<[f32; 3], Failure> {
    Ok([words.number()?, words.number()?, words.number()?])
}

fn channel(word: &str) -> Result<(bool, Axis), Failure> {
    let lower = word.to_ascii_lowercase();
    let axis = match lower.chars().next() {
        Some('x') => Axis::X,
        Some('y') => Axis::Y,
        Some('z') => Axis::Z,
        _ => return Err(Failure::broken(format!("{word:?} is not a channel"))),
    };
    match &lower[1..] {
        "rotation" => Ok((true, axis)),
        "position" => Ok((false, axis)),
        _ => Err(Failure::broken(format!("{word:?} is not a channel"))),
    }
}

/// `width` is how many numbers a frame has.
fn motion(words: &mut Words, width: usize) -> Result<Motion, Failure> {
    words.expect("Frames:")?;
    let frames = words.count()?;
    if frames == 0 {
        return Ok(Motion::default());
    }
    words.expect("Frame")?;
    words.expect("Time:")?;
    let step = f64::from(words.number()?);
    if step <= 0.0 {
        return Err(Failure::broken("the frames take no time"));
    }
    let count = frames.saturating_mul(width);
    // Every number may become a rotation with a time of its own.
    room(count.min(words.0.len() / 2), 24)?;
    let mut values = vec![];
    for _ in 0..count {
        values.push(words.number()?);
    }
    Ok(Motion { step, values })
}
