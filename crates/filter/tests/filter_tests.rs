use filter::{HandLandmarkSmoother, OneEuroFilter, OneEuroParams};

#[test]
fn test_filter_removes_high_frequency_noise_when_stationary() {
    let mut filter = OneEuroFilter::new(OneEuroParams {
        min_cutoff: 0.5,
        beta: 0.001,
        d_cutoff: 1.0,
    });

    let dt = 1.0 / 60.0;
    let mut t = 0.0;
    let true_val = 100.0;
    let mut smoothed_values = Vec::new();

    // Alternate noise around stationary true_val
    for i in 0..60 {
        let noise = if i % 2 == 0 { 2.0 } else { -2.0 };
        let noisy = true_val + noise;
        let out = filter.filter(noisy, t);
        if i > 20 {
            smoothed_values.push(out);
        }
        t += dt;
    }

    // Variance of smoothed values should be much lower than noise (amplitude 2.0)
    let max_dev = smoothed_values.iter().map(|&v| (v - true_val).abs()).fold(0.0f32, f32::max);
    assert!(max_dev < 1.0, "Filter should suppress stationary jitter, max deviation: {}", max_dev);
}

#[test]
fn test_filter_tracks_fast_movement_with_minimal_lag() {
    let mut filter = OneEuroFilter::new(OneEuroParams {
        min_cutoff: 1.0,
        beta: 0.05, // higher beta adapts quickly to speed
        d_cutoff: 1.0,
    });

    let dt = 1.0 / 60.0;
    let mut t = 0.0;
    let velocity = 500.0; // fast moving point in pixels/sec
    let mut pos = 0.0;
    let mut last_out = 0.0;

    for _ in 0..60 {
        pos += velocity * dt;
        last_out = filter.filter(pos, t);
        t += dt;
    }

    // Lag should be small when moving fast
    let lag = (pos - last_out).abs();
    assert!(lag < 25.0, "Lag during fast motion was too large: {}", lag);
}

#[test]
fn test_hand_smoother_preserves_21_landmarks() {
    let mut smoother = HandLandmarkSmoother::new(OneEuroParams::default());
    let mut landmarks = [[0.0f32; 3]; 21];
    for i in 0..21 {
        landmarks[i] = [i as f32 * 10.0, i as f32 * 5.0, 0.0];
    }

    let out = smoother.filter(&landmarks, 0.0);
    assert_eq!(out.len(), 21);
    for i in 0..21 {
        // First frame should match input directly
        assert!((out[i][0] - landmarks[i][0]).abs() < 1e-4);
        assert!((out[i][1] - landmarks[i][1]).abs() < 1e-4);
    }
}
