//! Small RFC 854 state machine. Decline unsupported options instead of
//! passing negotiation bytes into the VT parser. State survives TCP splits.
#[derive(Default)]
pub struct Decoder {
    state: u8,
    sub: Vec<u8>,
}

const IAC: u8 = 255;
const DO: u8 = 253;
const WILL: u8 = 251;
const SB: u8 = 250;

fn escaped(data: &[u8], out: &mut Vec<u8>) {
    for &b in data {
        out.push(b);
        if b == IAC {
            out.push(b);
        }
    }
}

pub fn input(data: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    escaped(data, &mut out);
    out
}

pub fn window(cols: u16, rows: u16) -> Vec<u8> {
    let mut out = vec![IAC, SB, 31];
    escaped(&cols.to_be_bytes(), &mut out);
    escaped(&rows.to_be_bytes(), &mut out);
    out.extend([IAC, 240]);
    out
}

impl Decoder {
    pub fn parse(&mut self, data: &[u8], cols: u16, rows: u16) -> (Vec<u8>, Vec<u8>) {
        let (mut text, mut reply) = (Vec::new(), Vec::new());
        for &b in data {
            self.state = match self.state {
                0 if b == IAC => IAC,
                0 => {
                    text.push(b);
                    0
                }
                IAC if b == IAC => {
                    text.push(b);
                    0
                }
                IAC if (SB..IAC).contains(&b) => b,
                WILL => {
                    reply.extend([IAC, if matches!(b, 0 | 1 | 3) { DO } else { 254 }, b]);
                    0
                }
                DO => {
                    reply.extend([
                        IAC,
                        if matches!(b, 0 | 3 | 24 | 31) {
                            WILL
                        } else {
                            252
                        },
                        b,
                    ]);
                    if b == 31 {
                        reply.extend(window(cols, rows));
                    }
                    0
                }
                SB if b == IAC => 1,
                SB => {
                    if self.sub.len() < 32 {
                        self.sub.push(b);
                    }
                    SB
                }
                1 if b == 240 => {
                    if self.sub == [24, 1] {
                        reply.extend([IAC, SB, 24, 0]);
                        reply.extend(b"xterm-256color");
                        reply.extend([IAC, 240]);
                    }
                    self.sub.clear();
                    0
                }
                1 => SB,
                _ => 0,
            }
        }
        (text, reply)
    }
}

#[test]
fn fragmented_options() {
    let mut d = Decoder::default();
    assert_eq!(d.parse(&[65, IAC], 80, 24).0, b"A");
    assert_eq!(
        d.parse(&[WILL, 1, IAC, DO, 200, IAC, IAC], 80, 24),
        (vec![255], vec![IAC, DO, 1, IAC, 252, 200])
    );
    assert_eq!(
        window(255, 24),
        [255, 250, 31, 0, 255, 255, 0, 24, 255, 240]
    );
}
