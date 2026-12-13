use super::*;
use crate::spawning::Rng;

#[test]
fn a_swarm_is_rolled_of_three_to_six_butterflies_at_twenty_to_forty() {
    let mut dice = Rng::of(0, 0, 0x369);
    let mut counts = [0_u32; 7];
    let mut glows = 0;
    for _ in 0..2000 {
        let swarm = Swarm::new(&mut dice);
        let [x, y] = swarm.way;
        assert!(((x * x + y * y).sqrt() - 1.0).abs() < 1e-5);
        assert!((0.0..=0.3).contains(&swarm.turn));
        assert!((20.0..=40.0).contains(&swarm.speed) && swarm.speed.fract() == 0.0);
        counts[swarm.flies.len()] += 1;
        glows += u32::from(swarm.glow);
        for fly in &swarm.flies {
            let [x, y, z] = fly.offset;
            assert!(x.abs() <= 5.0 && y.abs() <= 5.0 && (8.0..=32.0).contains(&z));
            assert_eq!((fly.velocity, fly.timer, fly.life), ([0.0; 3], 0.0, LIFE));
            assert!(fly.colour.iter().all(|c| (0.0..=1.0).contains(c)));
        }
    }
    assert_eq!(counts[..3], [0; 3]);
    assert!(counts[3..].iter().all(|&n| n > 400), "{counts:?}");
    // One in 31 glows: some 65 of 2000.
    assert!((40..90).contains(&glows), "{glows}");
}

#[test]
fn a_butterfly_flutters_about_the_point_above_its_swarm_and_its_life_loops() {
    let mut dice = Rng::of(0, 0, 7);
    let mut fly = Fly::new(&mut dice);
    // Its first frame turns it at once, at most FLUTTER and PULL a second.
    fly.update(0.05, &mut dice);
    let speed = fly.velocity.iter().map(|v| v * v).sum::<f32>().sqrt();
    assert!(speed > 0.0 && speed <= FLUTTER + PULL + 1e-4, "{speed}");
    assert!((0.45..=1.15).contains(&fly.timer), "{}", fly.timer);
    assert!((fly.life - (LIFE - 5.0)).abs() < 1e-3);
    // Its life of 255 falls 100 a second and loops: after 3 s more, 255 − 305 + 255.
    for _ in 0..60 {
        fly.update(0.05, &mut dice);
    }
    assert!((fly.life - 205.0).abs() < 0.01, "{}", fly.life);
    // Pulled toward the point above its swarm, it stays about it.
    for _ in 0..4000 {
        fly.update(0.05, &mut dice);
        let [x, y, z] = fly.offset;
        assert!(x.abs() < 40.0 && y.abs() < 40.0 && (z - ABOVE).abs() < 40.0);
    }
}
