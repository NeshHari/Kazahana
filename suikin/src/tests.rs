//! What every sound has to be, measured at the rates speakers have.

use super::*;
use mixer::{Ear, Mixer, Part, Shape};
use std::f64::consts::TAU;

const RATES: [f64; 2] = [44_100.0, 48_000.0];

fn hear(sound: Box<Sound>, rate: f64) -> Vec<f64> {
    let mut mixer = Mixer::new(rate);
    mixer.add(sound, &mut drop);
    std::iter::from_fn(|| (!mixer.silent()).then(|| f64::from(mixer.next(&mut drop)[0]))).collect()
}
/// The power at each frequency, in Hz.
fn spectrum(v: &[f64], rate: f64) -> Vec<(f64, f64)> {
    fn fourier(v: &[(f64, f64)]) -> Vec<(f64, f64)> {
        if v.len() == 1 {
            return v.to_vec();
        }
        let half = |from: usize| fourier(&v.iter().copied().skip(from).step_by(2).collect::<Vec<_>>());
        let (a, b, n) = (half(0), half(1), v.len());
        let turned: Vec<_> = b
            .iter()
            .enumerate()
            .map(|(k, (x, y))| {
                let (s, c) = (-TAU * k as f64 / n as f64).sin_cos();
                (x * c - y * s, x * s + y * c)
            })
            .collect();
        let plus = a.iter().zip(&turned).map(|(a, b)| (a.0 + b.0, a.1 + b.1));
        plus.chain(a.iter().zip(&turned).map(|(a, b)| (a.0 - b.0, a.1 - b.1))).collect()
    }
    let n = v.len().next_power_of_two().max(8192);
    let mut all: Vec<_> = v.iter().map(|x| (*x, 0.0)).collect();
    all.resize(n, (0.0, 0.0));
    fourier(&all)[1..n / 2]
        .iter()
        .enumerate()
        .map(|(k, (x, y))| ((k + 1) as f64 * rate / n as f64, x * x + y * y))
        .collect()
}
fn decibel(power: f64) -> f64 {
    10.0 * (power + 1e-20).log10()
}
#[derive(Debug)]
struct Measured {
    /// How long it is heard, and how long it takes to be there, in milliseconds.
    long: f64,
    attack: f64,
    /// In dB: its loudest sample, its loudness, what is below 200 and above 4000 Hz, the largest step between two samples.
    peak: f64,
    loud: f64,
    low: f64,
    hiss: f64,
    leap: f64,
    /// Where the middle of its spectrum is, in Hz, and the share of its power between 250 and 900 Hz.
    centre: f64,
    body: f64,
}
fn measure(v: &[f64], rate: f64) -> Measured {
    let most = v.iter().fold(0.0, |m: f64, x| m.max(x.abs()));
    let ms = rate / 1000.0;
    // The envelope: the loudest of the two milliseconds around each half of one, so that a slow wave has one too.
    let hill: Vec<f64> = (0..v.len())
        .step_by((ms / 2.0) as usize)
        .map(|i| {
            v[i.saturating_sub(ms as usize)..(i + ms as usize).min(v.len())]
                .iter()
                .fold(0.0, |m: f64, x| m.max(x.abs()))
        })
        .collect();
    let first = |share: f64| hill.iter().position(|h| *h > share * most).unwrap() as f64 * 0.5;
    let s = spectrum(v, rate);
    let whole: f64 = s.iter().map(|(_, p)| p).sum();
    let part =
        |low: f64, high: f64| s.iter().filter(|(f, _)| (low..high).contains(f)).map(|(_, p)| p).sum::<f64>() / whole;
    let mut ear = Ear::new(rate);
    Measured {
        long: hill.iter().rposition(|h| *h > 0.01 * most).unwrap() as f64 * 0.5,
        attack: first(0.9) - first(0.1),
        peak: decibel(most * most),
        loud: decibel(v.iter().map(|x| ear.hear(*x).powi(2)).sum::<f64>() / (rate / 10.0)),
        low: decibel(part(0.0, 200.0)),
        hiss: decibel(part(4000.0, rate)),
        leap: decibel(v.windows(2).map(|w| (w[1] - w[0]).powi(2)).fold(0.0, f64::max) / (most * most)),
        centre: s.iter().map(|(f, p)| f * p).sum::<f64>() / whole,
        body: part(250.0, 900.0),
    }
}
/// Every sound of a set, played four times, measured.
fn all(set: &str, rate: f64) -> Vec<(String, Vec<Measured>)> {
    let mut engine = Engine::new(rate as u64);
    score::names()
        .map(|name| {
            let four = (0..4).map(|_| measure(&hear(engine.sound(set, &name, 1.0, 0.0, 0.0), rate), rate)).collect();
            (name, four)
        })
        .collect()
}

#[test]
fn every_sound_is_soft_round_and_as_loud_as_it_is_written() {
    for rate in RATES {
        // The range for the centre of its spectrum, the shortest attack, and the least share of its power in the body.
        for (set, centre, attack, body) in
            [("cream", 250.0..1000.0, 1.0, 0.6), ("dew", 250.0..1000.0, 1.0, 0.6), ("drop", 230.0..1300.0, 3.0, 0.0)]
        {
            for (name, four) in all(set, rate) {
                let long = match name.as_str() {
                    "release" => 60.0..220.0,
                    "splash" => 600.0..1250.0,
                    "notice" | "done" => 250.0..620.0,
                    "overview" => 230.0..520.0,
                    n if n.starts_with("step") => 80.0..260.0,
                    _ => 110.0..460.0,
                };
                for m in &four {
                    let so = long.contains(&m.long)
                        && m.attack >= attack
                        && m.peak < -14.0
                        && m.low < -14.0
                        && m.hiss < -45.0
                        && m.leap < -12.0;
                    assert!(so && centre.contains(&m.centre) && m.body >= body, "{set}/{name} at {rate}: {m:?}");
                    assert!(
                        (m.loud - PRESS - score::loudness(&name)).abs() < 1.2,
                        "{set}/{name} at {rate} is at {:.1} dB, not {:.1}",
                        m.loud,
                        PRESS + score::loudness(&name)
                    );
                }
            }
        }
    }
}
#[test]
fn each_step_is_higher_than_the_one_before_whatever_the_chance() {
    for rate in RATES {
        for (set, _) in voice::SETS {
            let steps = &all(set, rate)[..8];
            for w in steps.windows(2) {
                let (below, above) = (
                    w[0].1.iter().map(|m| m.centre).fold(0.0, f64::max),
                    w[1].1.iter().map(|m| m.centre).fold(1e9, f64::min),
                );
                assert!(below < above, "{set}/{}: {above:.0} after {below:.0} Hz", w[1].0);
            }
        }
    }
}
#[test]
fn a_note_is_as_high_at_every_rate() {
    for rate in RATES {
        // The bell has notes that stand still.
        let v = hear(score::write("", score::BELL, 0.0, &Scale::default(), &mut Luck::none()), rate);
        let s = spectrum(&v[..(0.15 * rate) as usize], rate);
        let top = s.iter().max_by(|a, b| a.1.total_cmp(&b.1)).unwrap().0;
        assert!((top - 523.25).abs() < 6.0, "{top} at {rate}");
        // And it takes as long.
        assert!((v.len() as f64 / rate - 5.2).abs() < 0.01, "{}", v.len() as f64 / rate);
    }
}
#[test]
fn another_speaker_does_not_move_what_is_still_to_come() {
    for (from, to) in [(48_000.0, 96_000.0), (96_000.0, 48_000.0), (44_100.0, 48_000.0), (48_000.0, 44_100.0)] {
        let tick = |at| Part {
            at,
            loud: 1.0,
            is: Shape::Drop { note: 1000.0, bend: 0.0, glide: 1.0, attack: 0.001, last: 0.002, second: 0.0 },
        };
        let mut mixer = Mixer::new(from);
        mixer.add(Sound::new(vec![tick(0.7), tick(1.0)], f64::INFINITY, 1.0, false), &mut drop);
        assert!((0..(from / 2.0) as usize).all(|_| mixer.next(&mut drop)[0] == 0.0));
        mixer.at(to);
        let v: Vec<f32> = std::iter::from_fn(|| (!mixer.silent()).then(|| mixer.next(&mut drop)[0])).collect();
        let first = |after: f64| {
            0.5 + v.iter().enumerate().position(|(i, v)| i as f64 / to > after - 0.5 && *v != 0.0).unwrap() as f64 / to
        };
        let heard = [first(0.0), first(0.9)];
        assert!((heard[0] - 0.7).abs() < 1e-4 && (heard[1] - 1.0).abs() < 1e-4, "{from} to {to}: {heard:?}");
    }
}
#[test]
fn no_two_are_quite_alike_but_nearly() {
    let mut engine = Engine::new(5);
    let twenty: Vec<_> = (0..20).map(|_| hear(engine.sound("cream", "press", 1.0, 0.0, 0.0), 48_000.0)).collect();
    let range = |f: fn(&Measured) -> f64| {
        let all: Vec<f64> = twenty.iter().map(|v| f(&measure(v, 48_000.0))).collect();
        (all.iter().copied().fold(f64::MAX, f64::min), all.iter().copied().fold(f64::MIN, f64::max))
    };
    assert!(twenty.iter().enumerate().all(|(i, a)| twenty[..i].iter().all(|b| a != b)));
    let ((low, high), (soft, loud)) = (range(|m| m.centre), range(|m| m.loud));
    assert!(
        high > low * 1.005 && high < low * 1.06 && loud > soft + 0.3 && loud < soft + 1.8,
        "{low}-{high} Hz, {soft}-{loud} dB"
    );
}
#[test]
fn a_tired_step_is_darker_and_drier() {
    for (set, _) in voice::SETS {
        for name in ["step1", "step8"] {
            let step = |tired| {
                let m = measure(&hear(Engine::new(3).sound(set, name, 1.0, 0.0, tired), 48_000.0), 48_000.0);
                (m.centre, m.loud)
            };
            let (fresh, tired) = (step(0.0), step(1.0));
            assert!(
                tired.0 < fresh.0 && tired.1 < fresh.1 && tired.1 > fresh.1 - 3.0,
                "{set}/{name}: {fresh:?} {tired:?}"
            );
        }
    }
}
#[test]
fn it_begins_and_ends_without_a_click_and_stops_softly() {
    for (set, _) in voice::SETS {
        for name in score::names() {
            let v = hear(Engine::new(9).sound(set, &name, 1.0, 0.0, 0.0), 48_000.0);
            assert!(v[0].abs() < 1e-5 && v[v.len() - 1].abs() < 1e-5, "{set}/{name}: {} {}", v[0], v[v.len() - 1]);
            assert!(v.iter().sum::<f64>().abs() / (v.len() as f64) < 1e-4);
        }
    }
    let mut mixer = Mixer::new(48_000.0);
    mixer.add(Engine::new(9).sound("", score::BELL, 1.0, 0.0, 0.0), &mut drop);
    let before: Vec<f32> = (0..4800).map(|_| mixer.next(&mut drop)[0]).collect();
    mixer.hush();
    let after: Vec<f32> = std::iter::from_fn(|| (!mixer.silent()).then(|| mixer.next(&mut drop)[0])).collect();
    let leap = |v: &[f32]| v.windows(2).map(|w| (w[1] - w[0]).abs()).fold(0.0, f32::max);
    assert!(after.len() <= 2881 && leap(&after) <= 1.2 * leap(&before[2400..]) && after[after.len() - 1].abs() < 1e-3);
}
#[test]
fn quick_steps_never_cancel_each_other() {
    // While one drop goes over into the next, there is no hole between them.
    for seed in 0..20 {
        let (mut engine, mut mixer) = (Engine::new(seed), Mixer::new(48_000.0));
        let mut v = Vec::new();
        for name in ["step5", "step4", "step3", "step2"].into_iter().cycle().take(12) {
            mixer.add(engine.sound("cream", name, 1.0, 0.0, 0.0), &mut drop);
            v.extend((0..48 * 84).map(|_| f64::from(mixer.next(&mut drop)[0])));
        }
        // What one drop alone has left when the next one comes.
        let one = hear(engine.sound("cream", "step5", 1.0, 0.0, 0.0), 48_000.0);
        let loudest = |v: &[f64]| v.iter().fold(0.0, |m: f64, x| m.max(x.abs()));
        let left = loudest(&one[48 * 84 - 192..48 * 84]) / loudest(&one);
        // The least of the loudest sample in any 4 ms, over a whole step.
        let least =
            v[48 * 84..].chunks(192).map(|c| c.iter().fold(0.0, |m: f64, x| m.max(x.abs()))).fold(1.0, f64::min);
        let most = v.iter().fold(0.0, |m: f64, x| m.max(x.abs()));
        assert!(least > 0.4 * left * most, "{seed}: {:.3}, and one alone {left:.3}", least / most);
    }
}
#[test]
fn a_creamy_drop_does_not_say_boing() {
    // It is within half a semitone of its note after 15 ms, the lowest and slowest of a list too.
    let v = &voice::SETS.iter().find(|(set, _)| *set == "cream").unwrap().1;
    for note in score::STEPS {
        let glide = v.glide * (440.0 / note).max(1.0);
        let cents = 1200.0 * (1.0 + v.bend * voice::DRIFT.deep.1 * (-0.015 / glide).exp()).log2();
        assert!(cents.abs() < 50.0, "{note} Hz: {cents:.0} cents beside it");
    }
}
#[test]
fn in_dew_nothing_slides() {
    // No part flows from note to note, and every drop is within half a semitone of its note 10 ms after it began, while it
    // still rises.
    for seed in 0..20 {
        for name in score::names() {
            for is in score::write("dew", &name, 0.0, &Scale::default(), &mut Luck::new(seed)).shapes() {
                match is {
                    Shape::Drop { bend, glide, .. } => {
                        let cents = 1200.0 * (1.0 + bend * (-0.010 / glide).exp()).log2();
                        assert!(cents.abs() < 50.0, "{name}: {cents:.0} cents beside its note");
                    }
                    Shape::Pour { .. } => panic!("{name} pours"),
                    Shape::Breath { .. } => {}
                }
            }
        }
    }
}
#[test]
fn what_slides_or_splashes_is_at_home_among_the_steps() {
    // Between a step and a press. The twelfth splash in a row is a ripple, softer and darker than the first.
    for (name, most) in
        [("open", 4.0), ("close", 4.0), ("next", 4.0), ("previous", 4.0), ("burst", 5.0), ("splash", 5.0)]
    {
        let over = score::loudness(name) - score::loudness("step5");
        assert!(over > 0.0 && over <= most && score::loudness(name) < score::loudness("press"), "{name}: {over}");
    }
    for (set, _) in voice::SETS {
        let mut engine = Engine::new(4);
        let row: Vec<_> = (0..12)
            .map(|i| {
                let Asked::Sound(_, sound) = engine.take(&format!("{set}/splash 0.6"), f64::from(i) * 535.7) else {
                    panic!()
                };
                measure(&hear(sound, 48_000.0), 48_000.0)
            })
            .collect();
        let (first, last) = (&row[0], &row[11]);
        assert!((6.0..10.5).contains(&(first.loud - last.loud)), "{set}: {} {}", first.loud, last.loud);
        assert!(last.centre < first.centre, "{set}: {} {}", first.centre, last.centre);
    }
}
#[test]
fn another_scale_has_other_notes() {
    let notes = |scale: &str, name: &str| -> Vec<i32> {
        let scale = Scale::named(scale).unwrap();
        let sound = score::write("dew", name, 0.0, &scale, &mut Luck::none());
        let of = |is| {
            if let Shape::Drop { note, .. } = is {
                Some((69.0 + 12.0 * (note / 440.0f64).log2()).round() as i32)
            } else {
                None
            }
        };
        sound.shapes().filter_map(of).collect()
    };
    let own = "C D E G A";
    // Its own is the one that is written.
    for (i, note) in score::STEPS.iter().enumerate() {
        assert_eq!(notes(own, &format!("step{}", i + 1)), [(69.0 + 12.0 * (note / 440.0).log2()).round() as i32]);
    }
    assert_eq!(notes(own, "choose"), [67, 72]);
    // Without its C, for a song that has a B there. A list still has eight notes, each higher.
    let list: Vec<i32> = (1..=8).flat_map(|i| notes("D E G A", &format!("step{i}"))).collect();
    assert_eq!(list, [62, 64, 67, 69, 74, 76, 79, 81]);
    assert_eq!(notes("D E G A", "choose"), [67, 74]);
    let all =
        |scale: &str, has: &[i32]| score::names().all(|n| notes(scale, &n).iter().all(|m| has.contains(&(m % 12))));
    assert!(all("D E G A", &[2, 4, 7, 9]) && all("F# Bb C", &[6, 10, 0]) && all("Cb", &[11]));
    assert!(["", "H", "C ##", "c", "é"].iter().all(|s| Scale::named(s).is_none()));
    // By a line, and then as loud as before.
    let mut engine = Engine::new(1);
    assert!(
        matches!(engine.take("scale D E G A", 0.0), Asked::Nothing)
            && matches!(engine.take("scale none", 0.0), Asked::Nothing)
    );
    let m = measure(&hear(engine.sound("dew", "step5", 1.0, 0.0, 0.0), 48_000.0), 48_000.0);
    assert!((m.loud - PRESS - score::loudness("step5")).abs() < 1.2 && m.centre > 560.0, "{m:?}");
}
#[test]
fn a_third_number_says_from_which_side() {
    let heard = |line: &str| {
        let Asked::Sound(_, sound) = Engine::new(1).take(line, 0.0) else { panic!("{line}") };
        let mut mixer = Mixer::new(48_000.0);
        mixer.add(sound, &mut drop);
        (0..2000).map(|_| mixer.next(&mut drop)).fold([0f32; 2], |m, v| [m[0].max(v[0].abs()), m[1].max(v[1].abs())])
    };
    let middle = heard("cream/press 0.5");
    assert!(middle[0] == middle[1] && heard("cream/press 0.5 0") == middle);
    let [left, right] = heard("cream/press 0.5 -0.3");
    assert!(left == middle[0] && (right / left - 0.7).abs() < 1e-4);
    let [left, right] = heard("cream/press 0.5 0.3");
    assert!(right == middle[1] && (left / right - 0.7).abs() < 1e-4);
    assert_eq!(heard("cream/press 0.5 7")[0], 0.0);
}
#[test]
fn what_is_no_sound_is_let_be() {
    let mut engine = Engine::new(1);
    for line in [
        "",
        "cream/press",
        "cream/press loud",
        "cream/none 1",
        "milk/press 1",
        "press 1",
        "cream/press 0",
        "cream/press NaN",
        "cream/press inf",
        "cream/press 1 left",
        "cream/press 1 NaN",
        "cream/press 1 0 0",
        "cream/step9 1",
        "cream/step0 1",
        "cream/bell 1",
    ] {
        assert!(matches!(engine.take(line, 0.0), Asked::Nothing), "{line}");
    }
    assert!(matches!(engine.take("ready", 0.0), Asked::Ready));
    // None of these counts as heard.
    let Asked::Sound(heard, _) = engine.take("drop/down 1 0.2", 0.0) else { panic!() };
    assert_eq!(heard, Heard { kind: "down".into(), name: "step6".into(), share: 1.0, side: 0.2 });
}
#[test]
fn the_usual_volume_is_soft_and_the_top_is_heard_beside_music() {
    // One of each sound, as a line asks for it.
    let level = |name: &str, volume: f64| {
        let Asked::Sound(_, sound) = Engine::new(4).take(&format!("cream/{name} {volume}"), 0.0) else {
            panic!("{name}")
        };
        measure(&hear(sound, 48_000.0), 48_000.0)
    };
    let press = |volume: f64| level("press", volume).loud;
    let whole = press(0.6) - decibel(0.36);
    assert!((press(0.3) - whole - decibel(0.09)).abs() < 0.01 && (press(1.0) - whole - MORE).abs() < 0.1);
    // Each twentieth is a little louder than the one before, and none is a leap.
    let all: Vec<f64> = (4..=20).map(|v| press(f64::from(v) / 20.0)).collect();
    assert!(all.windows(2).all(|w| w[1] > w[0] + 0.3 && w[1] < w[0] + 4.6), "{all:.1?}");
    // Alone, each keeps its form at the top.
    for name in score::names() {
        let (usual, top) = (level(&name, 0.6), level(&name, 1.0));
        assert!(
            top.peak < decibel(0.49) && (top.centre - usual.centre).abs() < 1.0 && top.hiss < -45.0,
            "{name}: {top:?}"
        );
    }
}
#[test]
fn nothing_piles_up() {
    let (mut engine, mut mixer) = (Engine::new(1), Mixer::new(48_000.0));
    for _ in 0..40 {
        mixer.add(engine.sound("drop", "splash", gain(1.0), 0.0, 0.0), &mut drop);
    }
    let mut n = 0;
    while !mixer.silent() {
        let v = mixer.next(&mut drop);
        assert!(v[0].abs() <= 1.0);
        n += 1;
    }
    assert!(n < 48_000 * 2);
}
#[test]
fn an_ear_hears_low_and_high_tones_less() {
    for rate in RATES {
        for (hz, curve) in [(100.0, -19.1), (250.0, -8.6), (500.0, -3.2), (1000.0, 0.0), (2000.0, 1.2)] {
            let mut ear = Ear::new(rate);
            let heard: f64 = (0..rate as usize).map(|i| ear.hear((TAU * hz * i as f64 / rate).sin()).powi(2)).sum();
            assert!(
                (decibel(heard / rate * 2.0) - curve).abs() < 0.3,
                "{hz} Hz at {rate}: {:.2}",
                decibel(heard / rate * 2.0)
            );
        }
    }
}
#[test]
fn after_a_stall_it_comes_back_softly() {
    let mut mixer = Mixer::new(48_000.0);
    mixer.add(Engine::new(2).sound("cream", "press", 1.0, 0.0, 0.0), &mut drop);
    let before: Vec<f32> = (0..1500).map(|_| mixer.next(&mut drop)[0]).collect();
    mixer.stalled();
    let after: Vec<f32> = (0..1500).map(|_| mixer.next(&mut drop)[0]).collect();
    let leap = |v: &[f32]| v.windows(2).map(|w| (w[1] - w[0]).abs()).fold(0.0, f32::max);
    assert!(after[0] == 0.0 && leap(&after) <= 1.2 * leap(&before));
}
