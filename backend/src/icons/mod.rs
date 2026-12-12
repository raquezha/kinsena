use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use utoipa::ToSchema;

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum ResolvedBrandIcon {
	Svg { path: String, color: String },
	Monogram { label: String, color: String },
}

#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct BrandMatchResponse {
	pub key: Option<String>,
	pub name: Option<String>,
	pub brand_icon: Option<ResolvedBrandIcon>,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct BrandSearchHit {
	pub key: String,
	pub name: String,
	pub brand_icon: ResolvedBrandIcon,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct LocalBrandEntry {
	label: String,
	hex: String,
}

#[derive(Deserialize)]
struct SvgBrandEntry {
	path: String,
	hex: String,
	title: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct BrandCatalogFile {
	local_brands: HashMap<String, LocalBrandEntry>,
	aliases: HashMap<String, String>,
	stop_words: Vec<String>,
	svgs: HashMap<String, SvgBrandEntry>,
}

pub struct BrandCatalog {
	data: BrandCatalogFile,
	stop_words: HashSet<String>,
}

impl BrandCatalog {
	pub fn embedded() -> Self {
		let raw = include_str!("../../assets/brands.json");
		let data: BrandCatalogFile =
			serde_json::from_str(raw).expect("embedded brands.json must be valid");
		let stop_words = data.stop_words.iter().cloned().collect();
		Self { data, stop_words }
	}

	pub fn resolve(&self, name: &str) -> BrandMatchResponse {
		let tokens: Vec<String> = name
			.to_lowercase()
			.split(|c: char| !c.is_ascii_alphanumeric())
			.filter(|t| !t.is_empty() && !self.stop_words.contains(*t))
			.map(ToString::to_string)
			.collect();

		let mut candidates = Vec::new();
		if tokens.len() >= 2 {
			for i in 0..(tokens.len() - 1) {
				candidates.push(format!("{}{}", tokens[i], tokens[i + 1]));
			}
		}
		candidates.extend(tokens);

		for raw_tok in candidates {
			let key = self
				.data
				.aliases
				.get(&raw_tok)
				.cloned()
				.unwrap_or(raw_tok);
			if let Some(brand) = self.data.local_brands.get(&key) {
				return BrandMatchResponse {
					key: Some(key.clone()),
					name: Some(brand.label.clone()),
					brand_icon: Some(ResolvedBrandIcon::Monogram {
						label: brand.label.clone(),
						color: format!("#{}", brand.hex.trim_start_matches('#')),
					}),
				};
			}
			if let Some(svg) = self.data.svgs.get(&key) {
				return BrandMatchResponse {
					key: Some(key),
					name: Some(svg.title.clone()),
					brand_icon: Some(ResolvedBrandIcon::Svg {
						path: svg.path.clone(),
						color: format!("#{}", svg.hex.trim_start_matches('#')),
					}),
				};
			}
		}

		BrandMatchResponse {
			key: None,
			name: None,
			brand_icon: None,
		}
	}

	pub fn search(&self, query: &str, limit: usize) -> Vec<BrandSearchHit> {
		let q = query.trim().to_lowercase();
		if q.is_empty() {
			return Vec::new();
		}
		let mut hits = Vec::new();
		let mut seen = HashSet::new();

		for (key, brand) in &self.data.local_brands {
			if hits.len() >= limit {
				break;
			}
			if key.contains(&q) || brand.label.to_lowercase().contains(&q) {
				if seen.insert(key.clone()) {
					hits.push(BrandSearchHit {
						key: key.clone(),
						name: brand.label.clone(),
						brand_icon: ResolvedBrandIcon::Monogram {
							label: brand.label.clone(),
							color: format!("#{}", brand.hex.trim_start_matches('#')),
						},
					});
				}
			}
		}

		for (key, svg) in &self.data.svgs {
			if hits.len() >= limit {
				break;
			}
			if (key.contains(&q) || svg.title.to_lowercase().contains(&q))
				&& seen.insert(key.clone())
			{
				hits.push(BrandSearchHit {
					key: key.clone(),
					name: svg.title.clone(),
					brand_icon: ResolvedBrandIcon::Svg {
						path: svg.path.clone(),
						color: format!("#{}", svg.hex.trim_start_matches('#')),
					},
				});
			}
		}

		hits
	}
}
