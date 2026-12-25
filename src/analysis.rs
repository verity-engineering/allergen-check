//! Allergen matching logic, ported from the `Ingredient_Allergen_Checker` spreadsheet
//! with the corrections agreed on when the formulas were reviewed:
//!
//! * Ingredients are separated by semicolons or line breaks only, because many
//!   chemical names contain commas (e.g. "2-Propenoic acid, ethyl ester").
//! * A term matches when it appears in the ingredient as a whole word,
//!   ignoring case and runs of whitespace.
//! * Every matching term is reported, grouped by primary allergen, not just the first.
//! * The totals count only real (non-empty) ingredients.

use serde::Serialize;
use std::collections::HashMap;
use std::error::Error;
use std::path::Path;

const DEFAULT_TERMS: &str = include_str!("../data/terms.csv");
const DEFAULT_PRIMARY: &str = include_str!("../data/primary.csv");

#[derive(Debug, Clone, Serialize)]
pub struct Term {
    pub term: String,
    pub primary: String,
    #[serde(skip)]
    normalized: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct Primary {
    pub name: String,
    pub notes: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct AllergenDb {
    pub terms: Vec<Term>,
    pub primaries: Vec<Primary>,
}

#[derive(Debug, Serialize)]
pub struct AllergenMatch {
    pub primary: String,
    pub notes: String,
    pub terms: Vec<String>,
}

#[derive(Debug, Serialize)]
pub struct IngredientResult {
    pub ingredient: String,
    pub status: &'static str,
    pub matches: Vec<AllergenMatch>,
}

#[derive(Debug, Serialize)]
pub struct AllergenCount {
    pub primary: String,
    pub notes: String,
    pub count: usize,
}

#[derive(Debug, Serialize)]
pub struct Summary {
    pub total: usize,
    pub flagged: usize,
    pub ok: usize,
    pub flag_rate: f64,
    pub allergen_types: usize,
    pub by_allergen: Vec<AllergenCount>,
}

#[derive(Debug, Serialize)]
pub struct Report {
    pub ingredients: Vec<IngredientResult>,
    pub summary: Summary,
}

impl AllergenDb {
    /// The allergen tables compiled into the binary (from `data/`).
    pub fn builtin() -> Self {
        Self::from_csv(DEFAULT_TERMS, DEFAULT_PRIMARY).expect("built-in allergen data is valid")
    }

    /// Load `terms.csv` and `primary.csv` from a directory.
    pub fn from_dir(dir: &Path) -> Result<Self, Box<dyn Error>> {
        let terms = std::fs::read_to_string(dir.join("terms.csv"))
            .map_err(|e| format!("{}: {e}", dir.join("terms.csv").display()))?;
        let primary = std::fs::read_to_string(dir.join("primary.csv"))
            .map_err(|e| format!("{}: {e}", dir.join("primary.csv").display()))?;
        Self::from_csv(&terms, &primary)
    }

    /// Parse the two tables. Each has a header row followed by two columns:
    /// `term,primary allergen` and `primary allergen,notes`.
    pub fn from_csv(terms_csv: &str, primary_csv: &str) -> Result<Self, Box<dyn Error>> {
        let mut primaries = Vec::new();
        for rec in csv::Reader::from_reader(primary_csv.as_bytes()).records() {
            let rec = rec?;
            let name = rec.get(0).unwrap_or("").trim().to_string();
            if name.is_empty() {
                continue;
            }
            let notes = rec.get(1).unwrap_or("").trim().to_string();
            primaries.push(Primary { name, notes });
        }

        let mut terms = Vec::new();
        for rec in csv::Reader::from_reader(terms_csv.as_bytes()).records() {
            let rec = rec?;
            let term = rec.get(0).unwrap_or("").trim().to_string();
            let primary = rec.get(1).unwrap_or("").trim().to_string();
            if term.is_empty() || primary.is_empty() {
                continue; // blank terms would match everything
            }
            if !primaries.iter().any(|p| p.name == primary) {
                return Err(format!(
                    "term {term:?} refers to primary allergen {primary:?}, which is not in primary.csv"
                )
                .into());
            }
            let normalized = normalize(&term);
            terms.push(Term { term, primary, normalized });
        }
        if terms.is_empty() {
            return Err("no allergen terms loaded".into());
        }
        Ok(Self { terms, primaries })
    }

    pub fn analyze(&self, text: &str) -> Report {
        let notes: HashMap<&str, &str> = self
            .primaries
            .iter()
            .map(|p| (p.name.as_str(), p.notes.as_str()))
            .collect();

        let ingredients: Vec<IngredientResult> = split_ingredients(text)
            .into_iter()
            .map(|ingredient| {
                let hay = normalize(&ingredient);
                // Group matches by primary allergen, in primary-table order.
                let mut grouped: Vec<AllergenMatch> = Vec::new();
                for t in self.terms.iter().filter(|t| contains_word(&hay, &t.normalized)) {
                    match grouped.iter_mut().find(|m| m.primary == t.primary) {
                        Some(m) => m.terms.push(t.term.clone()),
                        None => grouped.push(AllergenMatch {
                            primary: t.primary.clone(),
                            notes: notes.get(t.primary.as_str()).unwrap_or(&"").to_string(),
                            terms: vec![t.term.clone()],
                        }),
                    }
                }
                let order = |name: &str| self.primaries.iter().position(|p| p.name == name);
                grouped.sort_by_key(|m| order(&m.primary));
                IngredientResult {
                    status: if grouped.is_empty() { "OK" } else { "FLAG" },
                    ingredient,
                    matches: grouped,
                }
            })
            .collect();

        let total = ingredients.len();
        let flagged = ingredients.iter().filter(|i| !i.matches.is_empty()).count();
        let mut by_allergen: Vec<AllergenCount> = self
            .primaries
            .iter()
            .map(|p| AllergenCount {
                primary: p.name.clone(),
                notes: p.notes.clone(),
                count: ingredients
                    .iter()
                    .filter(|i| i.matches.iter().any(|m| m.primary == p.name))
                    .count(),
            })
            .collect();
        by_allergen.sort_by(|a, b| b.count.cmp(&a.count)); // stable: ties keep table order
        let allergen_types = by_allergen.iter().filter(|a| a.count > 0).count();

        Report {
            summary: Summary {
                total,
                flagged,
                ok: total - flagged,
                flag_rate: if total == 0 { 0.0 } else { flagged as f64 / total as f64 },
                allergen_types,
                by_allergen,
            },
            ingredients,
        }
    }
}

/// Split pasted text into ingredients on semicolons and line breaks.
pub fn split_ingredients(text: &str) -> Vec<String> {
    text.split(['\n', '\r', ';'])
        .map(|s| s.trim().trim_end_matches('.').trim())
        .filter(|s| !s.is_empty())
        .map(|s| s.split_whitespace().collect::<Vec<_>>().join(" "))
        .collect()
}

/// Lowercase and collapse whitespace so matching ignores case and spacing.
fn normalize(s: &str) -> String {
    s.to_lowercase().split_whitespace().collect::<Vec<_>>().join(" ")
}

/// True if `needle` occurs in `hay` without letters or digits directly
/// before or after it. Edges of the term that are punctuation, such as the
/// "(" in "(2-Hydroxyethyl) methacrylate", need no boundary.
fn contains_word(hay: &str, needle: &str) -> bool {
    let need_start = needle.chars().next().is_some_and(char::is_alphanumeric);
    let need_end = needle.chars().next_back().is_some_and(char::is_alphanumeric);
    hay.match_indices(needle).any(|(i, m)| {
        let before = hay[..i].chars().next_back();
        let after = hay[i + m.len()..].chars().next();
        (!need_start || !before.is_some_and(char::is_alphanumeric))
            && (!need_end || !after.is_some_and(char::is_alphanumeric))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn db() -> AllergenDb {
        AllergenDb::builtin()
    }

    #[test]
    fn exact_term_is_flagged() {
        // The spreadsheet's saved example (UN1917) showed OK; it should flag.
        let r = db().analyze("UN1917");
        assert_eq!(r.ingredients[0].status, "FLAG");
        assert_eq!(r.ingredients[0].matches[0].primary, "Ethyl Acrylate");
    }

    #[test]
    fn splits_on_semicolons_and_newlines_not_commas() {
        let parts = split_ingredients("Water; 2-Propenoic acid, ethyl ester\r\nGlycerin.\n\n");
        assert_eq!(parts, vec!["Water", "2-Propenoic acid, ethyl ester", "Glycerin"]);
        let r = db().analyze("Water; 2-Propenoic acid, ethyl ester");
        assert_eq!(r.ingredients[1].status, "FLAG");
    }

    #[test]
    fn whole_word_case_insensitive() {
        assert!(contains_word("amyl cinnamal", "cinnamal"));
        assert!(!contains_word("isoeugenol", "eugenol"));
        assert!(contains_word("benzophenone-3", "benzophenone"));
        assert!(!contains_word("hemato", "hema"));
        let r = db().analyze("ISOEUGENOL");
        assert_eq!(r.ingredients[0].matches[0].terms, vec!["Isoeugenol"]);
    }

    #[test]
    fn aliases_from_long_entries_match() {
        for name in ["Oxybenzone", "CAS 131-57-7", "Sulisobenzone", "9000-50-4", "3-phenylacrolein"] {
            assert_eq!(db().analyze(name).ingredients[0].status, "FLAG", "{name}");
        }
    }

    #[test]
    fn reports_multiple_allergens_and_summary() {
        let r = db().analyze("Water;HEMA / MMA copolymer;Geraniol;Oxybenzone;Aqua");
        let s = &r.summary;
        assert_eq!((s.total, s.flagged, s.ok), (5, 3, 2));
        let multi = &r.ingredients[1];
        let prims: Vec<_> = multi.matches.iter().map(|m| m.primary.as_str()).collect();
        assert_eq!(prims, vec!["2-Hydroxyethyl Methacrylate (HEMA)", "Methyl Methacrylate (MMA)"]);
        assert_eq!(s.allergen_types, 4);
        assert!(s.by_allergen.iter().all(|a| a.count == 1 || a.primary == "Ethyl Acrylate"));
    }

    #[test]
    fn empty_input() {
        let r = db().analyze("  \n ; ");
        assert_eq!(r.summary.total, 0);
        assert_eq!(r.summary.flag_rate, 0.0);
    }

    #[test]
    fn builtin_data_has_no_split_row_artifact() {
        // from_csv already rejects terms whose primary allergen is missing.
        assert!(db().primaries.iter().all(|p| p.name != "4065-45-6)"));
    }
}
