//! Grupos de la lista de la compra. Orden y reparto: *criterio FOOD OS* para recorrer la tienda; no
//! es una clasificación nutricional.
use serde::{Deserialize, Serialize};

use super::FoodInfo;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ShoppingGroup {
    Vegetables,
    Fruit,
    MeatPoultry,
    FishSeafood,
    Dairy,
    Grains,
    Legumes,
    OilsFats,
    Other,
}

impl ShoppingGroup {
    pub const ALL: [ShoppingGroup; 9] = [
        Self::Vegetables,
        Self::Fruit,
        Self::MeatPoultry,
        Self::FishSeafood,
        Self::Dairy,
        Self::Grains,
        Self::Legumes,
        Self::OilsFats,
        Self::Other,
    ];
    pub fn code(self) -> &'static str {
        match self {
            Self::Vegetables => "vegetables",
            Self::Fruit => "fruit",
            Self::MeatPoultry => "meat_poultry",
            Self::FishSeafood => "fish_seafood",
            Self::Dairy => "dairy",
            Self::Grains => "grains",
            Self::Legumes => "legumes",
            Self::OilsFats => "oils_fats",
            Self::Other => "other",
        }
    }
    pub fn parse(s: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|g| g.code() == s)
    }
    pub fn label_es(self) -> &'static str {
        match self {
            Self::Vegetables => "Verduras",
            Self::Fruit => "Fruta",
            Self::MeatPoultry => "Carne y aves",
            Self::FishSeafood => "Pescado y marisco",
            Self::Dairy => "Lácteos",
            Self::Grains => "Cereales",
            Self::Legumes => "Legumbres",
            Self::OilsFats => "Aceites y grasas",
            Self::Other => "Otros",
        }
    }
}

/// Categoría del catálogo FOOD OS (0003) → grupo de compra.
pub fn from_catalog_category(c: &str) -> Option<ShoppingGroup> {
    use ShoppingGroup::*;
    Some(match c {
        "vegetables" | "potatoes_tubers" => Vegetables,
        "fruit" => Fruit,
        "meat_poultry" => MeatPoultry,
        "fish_seafood" => FishSeafood,
        "dairy" => Dairy,
        "cereals_grains" => Grains,
        "legumes" => Legumes,
        "oils_fats" => OilsFats,
        "eggs" | "plant_proteins" | "nuts_seeds" | "sauces_condiments" => Other,
        _ => return None,
    })
}

/// Grupo de la fuente (nombres exactos de los grupos de USDA FoodData Central SR Legacy/Foundation).
pub fn from_source_group(g: &str) -> Option<ShoppingGroup> {
    use ShoppingGroup::*;
    Some(match g.trim() {
        "Poultry Products"
        | "Beef Products"
        | "Pork Products"
        | "Lamb, Veal, and Game Products"
        | "Sausages and Luncheon Meats" => MeatPoultry,
        "Finfish and Shellfish Products" => FishSeafood,
        "Dairy and Egg Products" => Dairy,
        "Vegetables and Vegetable Products" => Vegetables,
        "Fruits and Fruit Juices" => Fruit,
        "Cereal Grains and Pasta" | "Baked Products" | "Breakfast Cereals" => Grains,
        "Legumes and Legume Products" => Legumes,
        "Fats and Oils" => OilsFats,
        _ => return None,
    })
}

/// Orden: elección del usuario → categoría del registro → categoría del concepto → grupo de la
/// fuente → otros.
pub fn group_for(f: &FoodInfo) -> ShoppingGroup {
    f.group_override
        .or_else(|| f.category.as_deref().and_then(from_catalog_category))
        .or_else(|| {
            f.concept_category
                .as_deref()
                .and_then(from_catalog_category)
        })
        .or_else(|| f.source_group.as_deref().and_then(from_source_group))
        .unwrap_or(ShoppingGroup::Other)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::shopping::fixtures::info;

    #[test]
    fn orden_de_prioridad() {
        let mut f = info("x", "X");
        assert_eq!(group_for(&f), ShoppingGroup::Other);
        f.source_group = Some("Poultry Products".into());
        assert_eq!(group_for(&f), ShoppingGroup::MeatPoultry);
        f.concept_category = Some("legumes".into());
        assert_eq!(group_for(&f), ShoppingGroup::Legumes);
        f.category = Some("potatoes_tubers".into());
        assert_eq!(group_for(&f), ShoppingGroup::Vegetables);
        f.group_override = Some(ShoppingGroup::Grains);
        assert_eq!(group_for(&f), ShoppingGroup::Grains);
    }

    #[test]
    fn codigos_ida_y_vuelta() {
        for g in ShoppingGroup::ALL {
            assert_eq!(ShoppingGroup::parse(g.code()), Some(g));
        }
        assert_eq!(ShoppingGroup::parse("x"), None);
    }
}
