//! Lectura en streaming de arrays JSON grandes sin cargar el fichero entero en memoria.
//! Cada elemento se lee como `serde_json::Value` para que un elemento mal formado se informe
//! como error de fila y no detenga el resto.
use serde::de::{DeserializeSeed, Deserializer, IgnoredAny, MapAccess, SeqAccess, Visitor};
use std::fmt;
use std::io::{BufReader, Read};

use crate::error::{AppError, AppResult};

type ItemFn<'a> = dyn FnMut(usize, serde_json::Value) -> AppResult<()> + 'a;

struct Seq<'a, 'b> {
    f: &'a mut ItemFn<'b>,
    failure: &'a mut Option<AppError>,
    count: &'a mut usize,
}

impl<'de> Visitor<'de> for Seq<'_, '_> {
    type Value = ();
    fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str("un array JSON")
    }
    fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<(), A::Error> {
        while let Some(v) = seq.next_element::<serde_json::Value>()? {
            *self.count += 1;
            if let Err(e) = (self.f)(*self.count, v) {
                *self.failure = Some(e);
                return Err(serde::de::Error::custom("detenido"));
            }
        }
        Ok(())
    }
}

impl<'de> DeserializeSeed<'de> for Seq<'_, '_> {
    type Value = ();
    fn deserialize<D: Deserializer<'de>>(self, d: D) -> Result<(), D::Error> {
        d.deserialize_seq(self)
    }
}

/// Objeto raíz cuyo primer valor array con clave de `keys` se recorre elemento a elemento.
struct Root<'a, 'b> {
    keys: &'a [&'a str],
    f: &'a mut ItemFn<'b>,
    failure: &'a mut Option<AppError>,
    count: &'a mut usize,
    found: &'a mut Option<String>,
}

impl<'de> Visitor<'de> for Root<'_, '_> {
    type Value = ();
    fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str("un objeto JSON")
    }
    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<(), A::Error> {
        while let Some(k) = map.next_key::<String>()? {
            if self.found.is_none() && self.keys.contains(&k.as_str()) {
                *self.found = Some(k);
                map.next_value_seed(Seq {
                    f: &mut *self.f,
                    failure: &mut *self.failure,
                    count: &mut *self.count,
                })?;
            } else {
                map.next_value::<IgnoredAny>()?;
            }
        }
        Ok(())
    }
}

fn finish(res: serde_json::Result<()>, failure: Option<AppError>) -> AppResult<()> {
    if let Some(e) = failure {
        return Err(e);
    }
    res.map_err(|e| super::file_error(format!("JSON no válido: {e}")))
}

/// `{ "<clave>": [ … ] }`. Devuelve la clave encontrada.
pub fn object_array(reader: impl Read, keys: &[&str], f: &mut ItemFn) -> AppResult<String> {
    let mut failure = None;
    let mut count = 0;
    let mut found = None;
    let mut de = serde_json::Deserializer::from_reader(BufReader::with_capacity(1 << 16, reader));
    let res = (&mut de).deserialize_map(Root {
        keys,
        f,
        failure: &mut failure,
        count: &mut count,
        found: &mut found,
    });
    finish(res, failure)?;
    found.ok_or_else(|| {
        super::file_error(format!(
            "El fichero no contiene ninguna de las claves esperadas: {}.",
            keys.join(", ")
        ))
    })
}

/// `[ … ]` en la raíz.
pub fn top_array(reader: impl Read, f: &mut ItemFn) -> AppResult<()> {
    let mut failure = None;
    let mut count = 0;
    let mut de = serde_json::Deserializer::from_reader(BufReader::with_capacity(1 << 16, reader));
    let res = (&mut de).deserialize_seq(Seq {
        f,
        failure: &mut failure,
        count: &mut count,
    });
    finish(res, failure)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recorre_array_dentro_de_objeto() {
        let data = br#"{"Other": 1, "FoundationFoods": [{"a":1},{"a":2}], "x": [9]}"#;
        let mut seen = vec![];
        let k = object_array(&data[..], &["FoundationFoods"], &mut |i, v| {
            seen.push((i, v["a"].as_i64().unwrap()));
            Ok(())
        })
        .unwrap();
        assert_eq!(k, "FoundationFoods");
        assert_eq!(seen, vec![(1, 1), (2, 2)]);
    }

    #[test]
    fn clave_ausente_y_json_roto() {
        assert!(
            object_array(&br#"{"x": []}"#[..], &["FoundationFoods"], &mut |_, _| Ok(
                ()
            ))
            .is_err()
        );
        assert!(top_array(&br#"[{"a":1},"#[..], &mut |_, _| Ok(())).is_err());
    }
}
