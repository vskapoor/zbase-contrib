//! Decoded GIF and video link previews.
//!
//! A decoded preview keeps every frame in memory (up to 300 frames at up to
//! 480 px wide, so tens of megabytes) and again as atlas tiles once painted.
//! Only previews on screen are worth that, plus a few just scrolled past so
//! scrolling back a little does not restart them. At most `cap` previews are
//! kept, least recently seen evicted first, but a preview on screen is never
//! evicted: when more than `cap` are on screen together they all stay, rather
//! than push each other out and be decoded again and again.

use std::{
    collections::{HashMap, HashSet, VecDeque},
    sync::Arc,
};

use gpui_kit::RenderImage;

pub struct VideoPreviewCache {
    entries: HashMap<String, Arc<RenderImage>>,
    /// Cached keys, least recently on screen first.
    order: VecDeque<String>,
    /// Keys of the previews on screen as of the last [`Self::set_on_screen`].
    on_screen: HashSet<String>,
    /// Keys whose fetch or decode failed while on screen, so they are not
    /// tried again on every poll; forgotten once they leave the screen.
    failed: HashSet<String>,
    cap: usize,
}

impl VideoPreviewCache {
    pub fn new(cap: usize) -> Self {
        Self {
            entries: HashMap::new(),
            order: VecDeque::new(),
            on_screen: HashSet::new(),
            failed: HashSet::new(),
            cap,
        }
    }

    /// Keys on screen as of the last [`Self::set_on_screen`].
    pub fn on_screen(&self) -> &HashSet<String> {
        &self.on_screen
    }

    /// Whether a preview on screen should be decoded: not already kept, and
    /// not failed since it came on screen.
    pub fn needs_decode(&self, key: &str) -> bool {
        !self.entries.contains_key(key) && !self.failed.contains(key)
    }

    /// Records that a preview's fetch or decode failed. It is not asked for
    /// again until it has left the screen and come back.
    pub fn mark_failed(&mut self, key: String) {
        self.failed.insert(key);
    }

    /// The decoded previews by key, for drawing.
    pub fn entries(&self) -> &HashMap<String, Arc<RenderImage>> {
        &self.entries
    }

    /// Records which previews are on screen now: they become the most recently
    /// seen and cannot be evicted. Returns the images this pushes out, whose
    /// atlas tiles the caller must release.
    pub fn set_on_screen(&mut self, on_screen: HashSet<String>) -> Vec<Arc<RenderImage>> {
        let (shown, rest): (VecDeque<String>, VecDeque<String>) = std::mem::take(&mut self.order)
            .into_iter()
            .partition(|key| on_screen.contains(key));
        self.order = rest;
        self.order.extend(shown);
        self.failed.retain(|key| on_screen.contains(key));
        self.on_screen = on_screen;
        self.evict_offscreen_past_cap()
    }

    /// Caches a finished decode as the most recently seen. Returns the images
    /// it displaced (an older decode of the same key, or off-screen previews
    /// past the cap) for the caller to release.
    pub fn insert(&mut self, key: String, image: Arc<RenderImage>) -> Vec<Arc<RenderImage>> {
        let mut released = Vec::new();
        if let Some(previous) = self.entries.insert(key.clone(), image.clone()) {
            if !Arc::ptr_eq(&previous, &image) {
                released.push(previous);
            }
            self.order.retain(|existing| existing != &key);
        }
        self.order.push_back(key);
        released.extend(self.evict_offscreen_past_cap());
        released
    }

    /// Evicts the least recently seen off-screen previews while more than
    /// `cap` are kept.
    fn evict_offscreen_past_cap(&mut self) -> Vec<Arc<RenderImage>> {
        let mut released = Vec::new();
        if self.entries.len() <= self.cap {
            return released;
        }
        let mut kept = VecDeque::with_capacity(self.order.len());
        for key in std::mem::take(&mut self.order) {
            if self.entries.len() > self.cap && !self.on_screen.contains(&key) {
                if let Some(image) = self.entries.remove(&key) {
                    released.push(image);
                }
            } else {
                kept.push_back(key);
            }
        }
        self.order = kept;
        released
    }
}

#[cfg(test)]
mod tests {
    use std::{collections::HashSet, sync::Arc};

    use gpui_kit::RenderImage;
    use image::{Frame, RgbaImage};

    use super::VideoPreviewCache;

    fn video() -> Arc<RenderImage> {
        Arc::new(RenderImage::new(vec![Frame::new(RgbaImage::new(2, 2))]))
    }

    fn keys(cache: &VideoPreviewCache) -> Vec<&str> {
        let mut keys: Vec<&str> = cache.entries().keys().map(String::as_str).collect();
        keys.sort_unstable();
        keys
    }

    fn set(keys: &[&str]) -> HashSet<String> {
        keys.iter().map(|key| key.to_string()).collect()
    }

    #[test]
    fn previews_on_screen_are_never_evicted_however_many_there_are() {
        let mut cache = VideoPreviewCache::new(1);
        cache.set_on_screen(set(&["a", "b", "c"]));
        for key in ["a", "b", "c"] {
            assert!(cache.insert(key.into(), video()).is_empty());
        }
        assert_eq!(keys(&cache), ["a", "b", "c"]);
        // Nothing changes on screen: still nothing is released, so nothing
        // needs decoding again.
        assert!(cache.set_on_screen(set(&["a", "b", "c"])).is_empty());
        assert_eq!(keys(&cache), ["a", "b", "c"]);
    }

    #[test]
    fn scrolled_away_previews_go_least_recently_seen_first_once_past_the_cap() {
        let mut cache = VideoPreviewCache::new(2);
        let (a, b) = (video(), video());
        cache.set_on_screen(set(&["a", "b"]));
        assert!(cache.insert("a".into(), a.clone()).is_empty());
        assert!(cache.insert("b".into(), b.clone()).is_empty());
        // Scroll on: "a" leaves, then "b"; two kept is within the cap.
        assert!(cache.set_on_screen(set(&["b"])).is_empty());
        assert!(cache.set_on_screen(set(&["c"])).is_empty());
        // "c" decodes: three kept, so "a", seen longest ago, goes.
        let released = cache.insert("c".into(), video());
        assert_eq!(released.len(), 1);
        assert!(Arc::ptr_eq(&released[0], &a));
        assert_eq!(keys(&cache), ["b", "c"]);
        // Scroll on to "d": "b" is now the least recently seen.
        cache.set_on_screen(set(&["d"]));
        let released = cache.insert("d".into(), video());
        assert_eq!(released.len(), 1);
        assert!(Arc::ptr_eq(&released[0], &b));
        assert_eq!(keys(&cache), ["c", "d"]);
    }

    #[test]
    fn scrolling_back_to_a_kept_preview_makes_it_the_most_recent_again() {
        let mut cache = VideoPreviewCache::new(2);
        cache.set_on_screen(set(&["a"]));
        cache.insert("a".into(), video());
        cache.set_on_screen(set(&["b"]));
        cache.insert("b".into(), video());
        // Back to "a", then on to "c": "b" is the one seen longest ago now.
        cache.set_on_screen(set(&["a"]));
        cache.set_on_screen(set(&["c"]));
        cache.insert("c".into(), video());
        assert_eq!(keys(&cache), ["a", "c"]);
    }

    #[test]
    fn a_new_decode_of_a_cached_key_releases_the_old_one_only() {
        let mut cache = VideoPreviewCache::new(3);
        let (old, new) = (video(), video());
        cache.insert("a".into(), old.clone());
        let released = cache.insert("a".into(), new.clone());
        assert_eq!(released.len(), 1);
        assert!(Arc::ptr_eq(&released[0], &old));
        assert!(Arc::ptr_eq(&cache.entries()["a"], &new));
        assert!(cache.insert("a".into(), new).is_empty());
        assert_eq!(keys(&cache), ["a"]);
    }

    /// Measurement, not a check: decodes every clip in `ZBASE_VIDEO_COST_CLIPS`
    /// with the app's decoder, then replays one scroll through a conversation
    /// with those clips as GIF previews (two on screen at a time) under each
    /// cap, printing decode time and the frame memory kept.
    /// `ZBASE_VIDEO_COST_CLIPS=<dir> cargo test --release video_preview_cost -- --ignored --nocapture`
    #[test]
    #[ignore = "measurement; needs sample clips"]
    fn video_preview_cost() {
        let dir = std::env::var("ZBASE_VIDEO_COST_CLIPS").expect("ZBASE_VIDEO_COST_CLIPS");
        let mut decoded = Vec::new();
        let mut paths: Vec<_> = std::fs::read_dir(dir)
            .unwrap()
            .map(|entry| entry.unwrap().path())
            .collect();
        paths.sort();
        for path in paths {
            let bytes = std::fs::read(&path).unwrap();
            let started = std::time::Instant::now();
            let image =
                crate::util::video_decoder::decode_video_to_render_image(&bytes).expect("decodes");
            let elapsed = started.elapsed();
            let frame_bytes: usize = (0..image.frame_count())
                .map(|frame| image.as_bytes(frame).map_or(0, <[u8]>::len))
                .sum();
            let size = image.size(0);
            println!(
                "{}: {}x{}, {} frames, {:.1} MB of frames, decoded in {} ms",
                path.file_name().unwrap().to_string_lossy(),
                size.width.0,
                size.height.0,
                image.frame_count(),
                frame_bytes as f64 / 1e6,
                elapsed.as_millis()
            );
            decoded.push((image, frame_bytes));
        }

        // Nine GIF previews down a conversation, cycling through the clips;
        // the viewport shows two at a time and scrolls one step at a time.
        let previews: Vec<_> = (0..9).map(|i| &decoded[i % decoded.len()]).collect();
        for cap in [8, 3, 2, 1] {
            let mut cache = VideoPreviewCache::new(cap);
            let (mut decodes, mut peak) = (0, 0usize);
            for top in 0..previews.len() - 1 {
                let on_screen: HashSet<String> =
                    [top, top + 1].iter().map(|i| i.to_string()).collect();
                cache.set_on_screen(on_screen.clone());
                for key in &on_screen {
                    if cache.needs_decode(key) {
                        decodes += 1;
                        let (image, _) = previews[key.parse::<usize>().unwrap()];
                        cache.insert(key.clone(), image.clone());
                    }
                }
                let kept: usize = cache
                    .entries()
                    .keys()
                    .map(|key| previews[key.parse::<usize>().unwrap()].1)
                    .sum();
                peak = peak.max(kept);
            }
            // Scroll back to the top: how many must decode again.
            let mut redecodes = 0;
            for top in (0..previews.len() - 1).rev() {
                let on_screen: HashSet<String> =
                    [top, top + 1].iter().map(|i| i.to_string()).collect();
                cache.set_on_screen(on_screen.clone());
                for key in &on_screen {
                    if cache.needs_decode(key) {
                        redecodes += 1;
                        let (image, _) = previews[key.parse::<usize>().unwrap()];
                        cache.insert(key.clone(), image.clone());
                    }
                }
            }
            println!(
                "cap {cap}: peak {:.1} MB of frames (twice that with graphics copies), \
                 {decodes} decodes scrolling down, {redecodes} re-decodes scrolling back up",
                peak as f64 / 1e6
            );
        }
    }

    #[test]
    fn a_failed_preview_is_not_retried_until_it_leaves_the_screen_and_returns() {
        let mut cache = VideoPreviewCache::new(3);
        cache.set_on_screen(set(&["a"]));
        assert!(cache.needs_decode("a"));
        cache.mark_failed("a".into());
        // Still on screen, poll after poll: not asked for again.
        cache.set_on_screen(set(&["a"]));
        assert!(!cache.needs_decode("a"));
        // Scrolled away and back: one more try.
        cache.set_on_screen(set(&["b"]));
        cache.set_on_screen(set(&["a"]));
        assert!(cache.needs_decode("a"));
        // A kept preview never needs decoding.
        cache.insert("a".into(), video());
        assert!(!cache.needs_decode("a"));
    }

    #[test]
    fn a_decode_finishing_after_its_preview_scrolled_away_counts_against_the_cap() {
        let mut cache = VideoPreviewCache::new(1);
        cache.set_on_screen(set(&["a"]));
        cache.insert("a".into(), video());
        cache.set_on_screen(set(&["b"]));
        // "c" was requested earlier and finishes now, already off screen; it
        // is the most recently added, so the older off-screen "a" goes.
        let released = cache.insert("c".into(), video());
        assert_eq!(released.len(), 1);
        assert_eq!(keys(&cache), ["c"]);
    }
}
