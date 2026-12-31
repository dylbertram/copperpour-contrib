//! What an update resets because KiCad before 10.0.7 does not carry it (#2149).
//!
//! `UpdateItems` replaces the whole item. Before 10.0.7 KiCad's messages have
//! no field for a via's `free` flag or a pad's teardrop settings, so both come
//! back as KiCad's defaults. Only the board text shows them there. Refusing
//! would stop ordinary edits, so the call goes through and names what it reset.

use super::*;
use crate::proto::kiapi::board::types as board;
use crate::proto::kiapi::common::types as common;
use std::collections::BTreeMap;

const PAD: &str = "kiapi.board.types.Pad";
const VIA: &str = "kiapi.board.types.Via";
const FOOTPRINT: &str = "kiapi.board.types.FootprintInstance";

/// The settings one tool call reset, or that its dry run says it would.
#[derive(Debug, Clone, Default)]
pub struct ResetSettings {
    free_vias: BTreeSet<String>,
    /// Pad numbers by footprint reference.
    pads: BTreeMap<String, BTreeSet<String>>,
    /// Footprints whose pads could not be checked, by reference.
    unchecked: BTreeSet<String>,
}

/// The UUIDs of the vias and footprints in `items` without teardrop settings,
/// the footprints with their references. KiCad sends those settings with every
/// via and pad from 10.0.7 on, so there only a pad built from a library lacks
/// them.
fn without_teardrops(items: &[prost_types::Any]) -> (BTreeSet<String>, BTreeMap<String, String>) {
    let (mut vias, mut footprints) = (BTreeSet::new(), BTreeMap::new());
    for item in items {
        if let Some(via) = decode_as::<board::Via>(item, VIA) {
            if via.teardrop.is_none() {
                vias.insert(kiid_value(via.id));
            }
        } else if let Some(footprint) = decode_as::<board::FootprintInstance>(item, FOOTPRINT)
            && footprint.definition.iter().any(|definition| {
                definition
                    .items
                    .iter()
                    .filter_map(|item| decode_as::<board::Pad>(item, PAD))
                    .any(|pad| pad.teardrop.is_none())
            })
        {
            let reference = crate::builders::footprint_reference(&footprint).to_string();
            footprints.insert(kiid_value(footprint.id), reference);
        }
    }
    (vias, footprints)
}

/// Whether an update with `items` resets the settings [`ResetSettings`] names,
/// where an item has them.
pub fn update_resets_settings(items: &[prost_types::Any]) -> bool {
    let (vias, footprints) = without_teardrops(items);
    !vias.is_empty() || !footprints.is_empty()
}

impl ResetSettings {
    /// What an update with `items` resets, as KiCad's board text shows it.
    fn of(board_text: Option<&str>, items: &[prost_types::Any]) -> Self {
        let (vias, footprints) = without_teardrops(items);
        let Some(board) = board_text
            .and_then(|text| copperpour_sexp::parse_sexp(text).ok())
            .filter(|board| board.head() == Some("kicad_pcb"))
        else {
            return Self {
                unchecked: footprints.into_values().collect(),
                ..Self::default()
            };
        };
        let mut reset = Self::default();
        for via in board.find_all("via") {
            if let Some(id) = via.find_str("uuid").filter(|id| vias.contains(*id))
                && via.find_str("free") == Some("yes")
            {
                reset.free_vias.insert(id.to_string());
            }
        }
        for footprint in board.find_all("footprint") {
            let Some(reference) = footprint.find_str("uuid").and_then(|id| footprints.get(id))
            else {
                continue;
            };
            for pad in footprint.find_all("pad") {
                if pad.find("teardrops").is_some() {
                    let number = pad.get(1).and_then(|number| number.as_str());
                    reset
                        .pads
                        .entry(reference.clone())
                        .or_default()
                        .insert(number.unwrap_or_default().to_string());
                }
            }
        }
        reset
    }

    pub fn merge(&mut self, other: Self) {
        self.free_vias.extend(other.free_vias);
        for (reference, pads) in other.pads {
            self.pads.entry(reference).or_default().extend(pads);
        }
        self.unchecked.extend(other.unchecked);
    }

    /// What the caller is told, one sentence per setting. It reads the same
    /// for a dry run and an apply.
    pub fn notes(&self) -> Vec<String> {
        let list = |names: &BTreeSet<String>| names.iter().cloned().collect::<Vec<_>>().join(", ");
        let mut notes = Vec::new();
        if !self.free_vias.is_empty() {
            notes.push(format!(
                "the free setting of via(s) {}: KiCad's API does not carry it before 10.0.7, so \
                 this write turns it off, and KiCad may then change the via's net to that of \
                 copper it touches. To restore it, undo in KiCad or clear 'Automatically update \
                 via nets' in the via's properties",
                list(&self.free_vias)
            ));
        }
        if !self.pads.is_empty() {
            let pads: Vec<_> = self
                .pads
                .iter()
                .map(|(reference, pads)| format!("{reference} ({})", list(pads)))
                .collect();
            notes.push(format!(
                "the teardrop settings of pad(s) {}: this write resets them to KiCad's defaults, \
                 which usually removes the pads' teardrop copper. KiCad's API carries them only \
                 from 10.0.7 on. To restore them, undo in KiCad or set them again there",
                pads.join(", ")
            ));
        }
        if !self.unchecked.is_empty() {
            notes.push(format!(
                "the pad teardrop settings of {} could not be checked, because KiCad's board text \
                 could not be read; this write resets any that differ from KiCad's defaults",
                list(&self.unchecked)
            ));
        }
        notes
    }
}

/// What this client reset, and what it had reset when its open commit began,
/// which a dropped commit goes back to.
#[derive(Default)]
pub(super) struct ResetLog {
    now: ResetSettings,
    at_commit_start: ResetSettings,
}

impl KiCadIpcClient {
    fn reset_log(&self) -> std::sync::MutexGuard<'_, ResetLog> {
        self.reset_log
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// Note what an update with `items` would reset, for a dry run.
    /// [`Self::update_items_in`] notes it for the update itself.
    pub fn note_settings_reset_in(
        &self,
        document: &common::DocumentSpecifier,
        items: &[prost_types::Any],
    ) {
        let reset = self.settings_reset_in(document, items);
        self.reset_log().now.merge(reset);
    }

    /// The board text is read only when an item lacks teardrop settings.
    pub(super) fn settings_reset_in(
        &self,
        document: &common::DocumentSpecifier,
        items: &[prost_types::Any],
    ) -> ResetSettings {
        if !update_resets_settings(items) {
            return ResetSettings::default();
        }
        let text = self.save_document_to_string_in(document.clone()).ok();
        ResetSettings::of(text.as_deref(), items)
    }

    pub(super) fn settings_were_reset(&self, reset: ResetSettings) {
        self.reset_log().now.merge(reset);
    }

    pub(super) fn reset_log_commit_began(&self) {
        let mut log = self.reset_log();
        log.at_commit_start = log.now.clone();
    }

    pub(super) fn reset_log_commit_dropped(&self) {
        let mut log = self.reset_log();
        log.now = log.at_commit_start.clone();
    }

    /// Everything noted so far, for the tool's reply.
    pub fn take_settings_reset(&self) -> ResetSettings {
        std::mem::take(&mut self.reset_log().now)
    }
}
