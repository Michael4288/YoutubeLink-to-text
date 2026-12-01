use crate::transcript::SubtitleTrack;
use std::collections::HashSet;

pub type TrackIdentity = (String, String);

pub fn identity(track: &SubtitleTrack) -> TrackIdentity {
    (track.code.clone(), track.source.clone())
}

pub fn visible_indices(tracks: &[SubtitleTrack], query: &str) -> Vec<usize> {
    let query = query.trim().to_lowercase();
    tracks
        .iter()
        .enumerate()
        .filter_map(|(index, track)| {
            let matches = query.is_empty()
                || track.code.to_lowercase().contains(&query)
                || track.name.to_lowercase().contains(&query)
                || track.source.to_lowercase().contains(&query);
            matches.then_some(index)
        })
        .collect()
}

pub fn update_visible_selection(
    selected: &mut HashSet<TrackIdentity>,
    tracks: &[SubtitleTrack],
    visible: &[usize],
    selected_visible: &HashSet<usize>,
) {
    for index in visible {
        let Some(track) = tracks.get(*index) else { continue };
        let key = identity(track);
        if selected_visible.contains(index) {
            selected.insert(key);
        } else {
            selected.remove(&key);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tracks() -> Vec<SubtitleTrack> {
        vec![
            SubtitleTrack { code: "es".into(), name: "Español".into(), source: "manual".into(), manual: true },
            SubtitleTrack { code: "fr".into(), name: "Français".into(), source: "automático".into(), manual: false },
            SubtitleTrack { code: "en".into(), name: "English".into(), source: "manual + automático".into(), manual: true },
        ]
    }

    #[test]
    fn matches_trimmed_case_insensitive_code_name_and_source() {
        let tracks = tracks();
        assert_eq!(visible_indices(&tracks, "  ES "), [0]);
        assert_eq!(visible_indices(&tracks, "FRANÇAIS"), [1]);
        assert_eq!(visible_indices(&tracks, "AUTOMÁTICO"), [1, 2]);
    }

    #[test]
    fn empty_filter_restores_original_order() {
        assert_eq!(visible_indices(&tracks(), "  "), [0, 1, 2]);
    }

    #[test]
    fn changing_visible_selection_preserves_hidden_tracks() {
        let tracks = tracks();
        let mut selected = HashSet::from([identity(&tracks[0]), identity(&tracks[1])]);
        update_visible_selection(&mut selected, &tracks, &[0, 2], &HashSet::from([2]));
        assert!(!selected.contains(&identity(&tracks[0])));
        assert!(selected.contains(&identity(&tracks[1])));
        assert!(selected.contains(&identity(&tracks[2])));
    }
}
