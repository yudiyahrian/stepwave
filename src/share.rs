//! A song as a link. A whole song is about 200 bytes, so it fits into the address of the page.

use stepwave_engine::song::Song;

/// 64 characters that are allowed everywhere in an address.
const LETTERS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";

pub fn to_link(song: &Song) -> String {
    let mut text = String::new();
    for chunk in song.to_bytes().chunks(3) {
        let bits = (0..3).fold(0, |bits, n| bits << 8 | u32::from(chunk.get(n).copied().unwrap_or(0)));
        for n in 0..=chunk.len() {
            text.push(char::from(LETTERS[(bits >> (18 - 6 * n) & 63) as usize]));
        }
    }
    text
}

/// `None` if the link was cut off or changed.
pub fn from_link(link: &str) -> Option<Song> {
    let mut bytes = Vec::with_capacity(link.len() / 4 * 3);
    for chunk in link.as_bytes().chunks(4) {
        if chunk.len() == 1 {
            return None;
        }
        let mut bits = 0;
        for n in 0..4 {
            let letter = chunk.get(n).map_or(Some(0), |letter| LETTERS.iter().position(|l| l == letter))?;
            bits = bits << 6 | letter as u32;
        }
        bytes.extend(&bits.to_be_bytes()[1..chunk.len()]);
    }
    Song::from_bytes(&bytes)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::songs::Example;

    #[test]
    fn a_link_brings_the_song_back() {
        for example in Example::ALL {
            let link = to_link(&example.song());
            assert_eq!(from_link(&link), Some(example.song()));
            assert!(link.len() <= Song::MOST_BYTES * 4 / 3 + 1);
            for end in 0..link.len() {
                assert_eq!(from_link(&link[..end]), None, "cut off after {end}");
            }
        }
        for text in ["", "A", "hello", "😀", "%20%20", "AQAA"] {
            assert_eq!(from_link(text), None, "{text}");
        }
    }
}
