//! The protocol between libseat and seatd (protocol.h of seatd 0.9). A message is its number and
//! its length, two bytes each, and then its body.

/// The longest path a desktop may send.
const PATH: usize = 256;

#[derive(Debug, PartialEq)]
pub enum Asked {
    Seat,
    Leave,
    Open(String),
    Close(i32),
    /// It has stopped: the answer to `asleep`.
    Stopped,
    Switch(i32),
    Ping,
}

/// Takes the next whole message out of `heard`. None while more has to come. An error is something
/// libseat never sends; what follows it cannot be read.
pub fn next(heard: &mut Vec<u8>) -> Result<Option<Asked>, String> {
    let Some(head) = heard.get(..4) else { return Ok(None) };
    let (what, long) = (u16::from_ne_bytes([head[0], head[1]]), u16::from_ne_bytes([head[2], head[3]]) as usize);
    if long > PATH + 2 {
        return Err(format!("message {what} is too long: {long} bytes"));
    }
    let Some(body) = heard.get(4..4 + long) else { return Ok(None) };
    let number = || {
        <[u8; 4]>::try_from(body)
            .map(i32::from_ne_bytes)
            .map_err(|_| format!("message {what} has no valid number in it"))
    };
    let empty =
        |a: Asked| if body.is_empty() { Ok(a) } else { Err(format!("message {what} is {long} bytes too long")) };
    let asked = match what {
        1 => empty(Asked::Seat)?,
        2 => empty(Asked::Leave)?,
        3 => Asked::Open(path(body).ok_or("message 3 has no valid path in it")?),
        4 => Asked::Close(number()?),
        5 => empty(Asked::Stopped)?,
        6 => Asked::Switch(number()?),
        7 => empty(Asked::Ping)?,
        _ => return Err(format!("there is no message {what}")),
    };
    heard.drain(..4 + long);
    Ok(Some(asked))
}
/// Its length, which counts the zero at the end, and then the text.
fn path(body: &[u8]) -> Option<String> {
    let (long, text) = body.split_at_checked(2)?;
    let text = text.strip_suffix(&[0])?;
    (u16::from_ne_bytes([long[0], long[1]]) as usize == text.len() + 1 && !text.contains(&0))
        .then(|| String::from_utf8(text.into()).ok())?
}

fn word(what: u16, body: &[u8]) -> Vec<u8> {
    [&(what | 1 << 15).to_ne_bytes()[..], &(body.len() as u16).to_ne_bytes(), body].concat()
}
pub fn seat(name: &str) -> Vec<u8> {
    let text = [name.as_bytes(), &[0]].concat();
    word(1, &[&(text.len() as u16).to_ne_bytes()[..], &text].concat())
}
pub fn left() -> Vec<u8> {
    word(2, &[])
}
/// The open file is sent along with it.
pub fn opened(device: i32) -> Vec<u8> {
    word(3, &device.to_ne_bytes())
}
pub fn closed() -> Vec<u8> {
    word(4, &[])
}
/// The desktop may not use the seat from now on.
pub fn asleep() -> Vec<u8> {
    word(5, &[])
}
pub fn awake() -> Vec<u8> {
    word(6, &[])
}
pub fn pong() -> Vec<u8> {
    word(7, &[])
}
pub fn switched() -> Vec<u8> {
    word(8, &[])
}
pub fn stopped() -> Vec<u8> {
    word(9, &[])
}
/// `why` is an errno.
pub fn refused(why: i32) -> Vec<u8> {
    word(0x7fff, &why.to_ne_bytes())
}

#[cfg(test)]
pub mod tests {
    use super::*;

    /// As libseat says it.
    pub fn say(what: u16, body: &[u8]) -> Vec<u8> {
        [&what.to_ne_bytes()[..], &(body.len() as u16).to_ne_bytes(), body].concat()
    }
    pub fn say_open(path: &str) -> Vec<u8> {
        say(3, &[&(path.len() as u16 + 1).to_ne_bytes()[..], path.as_bytes(), &[0]].concat())
    }
    #[test]
    fn every_word_is_understood_and_half_of_one_waits() {
        let mut heard = [
            say(1, &[]),
            say_open("/dev/dri/card0"),
            say(4, &7i32.to_ne_bytes()),
            say(5, &[]),
            say(6, &3i32.to_ne_bytes()),
            say(7, &[]),
            say(2, &[]),
        ]
        .concat();
        let last = heard.pop().unwrap();
        let mut all = vec![];
        while let Some(a) = next(&mut heard).unwrap() {
            all.push(a);
        }
        assert_eq!(
            all,
            [
                Asked::Seat,
                Asked::Open("/dev/dri/card0".into()),
                Asked::Close(7),
                Asked::Stopped,
                Asked::Switch(3),
                Asked::Ping
            ]
        );
        assert_eq!(heard.len(), 3);
        heard.push(last);
        assert_eq!(next(&mut heard), Ok(Some(Asked::Leave)));
        assert_eq!((next(&mut heard), heard.len()), (Ok(None), 0));
    }
    #[test]
    fn what_no_libseat_says_is_an_error_and_no_crash() {
        let path = |long: u16, text: &[u8]| say(3, &[&long.to_ne_bytes()[..], text].concat());
        for mut wrong in [
            say(0, &[]),
            say(8, &[]),
            say(0xffff, &[]),
            say(4, &[1, 2]),
            say(5, &[1]),
            say(3, &[]),
            say(3, &[1]),
            path(3, b"/a"),
            path(9, b"/a\0"),
            path(4, b"/\0a\0"),
            path(2, &[0xff, 0]),
        ] {
            assert!(next(&mut wrong).is_err(), "{wrong:?}");
        }
        // One that says it will be long is not waited for.
        assert!(next(&mut vec![3, 0, 0xff, 0xff]).is_err());
        // Garbage of every length.
        for n in 0..300 {
            for byte in [0, 1, 3, 0x7f, 0xff] {
                let mut heard = vec![byte; n];
                while let Ok(Some(_)) = next(&mut heard) {}
            }
        }
    }
    #[test]
    fn it_is_answered_as_libseat_wants_it() {
        assert_eq!(
            seat("seat0"),
            [&0x8001u16.to_ne_bytes()[..], &8u16.to_ne_bytes(), &6u16.to_ne_bytes(), b"seat0\0"].concat()
        );
        assert_eq!(opened(2), [&0x8003u16.to_ne_bytes()[..], &4u16.to_ne_bytes(), &2i32.to_ne_bytes()].concat());
        // These have no body: libseat drops the connection if there is one.
        for (word, what) in
            [(left(), 2u16), (closed(), 4), (asleep(), 5), (awake(), 6), (pong(), 7), (switched(), 8), (stopped(), 9)]
        {
            assert_eq!(word, [(what + 0x8000).to_ne_bytes(), [0, 0]].concat());
        }
        assert_eq!(refused(13)[..2], 0xffffu16.to_ne_bytes());
    }
}
