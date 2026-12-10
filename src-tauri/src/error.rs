use serde::{Serialize, Serializer};

/// Error único de la app. Se serializa como `{ kind, field?, message }` para el frontend.
/// Nunca incluye datos de salud del usuario en el mensaje.
#[derive(Debug, thiserror::Error)]
pub enum AppError {
    #[error("{message}")]
    Validation { field: String, message: String },
    #[error("error de base de datos: {0}")]
    Db(#[from] rusqlite::Error),
    #[error("error de serialización: {0}")]
    Json(#[from] serde_json::Error),
    #[error("{0}")]
    State(String),
}

impl AppError {
    pub fn validation(field: impl Into<String>, message: impl Into<String>) -> Self {
        AppError::Validation {
            field: field.into(),
            message: message.into(),
        }
    }
}

impl Serialize for AppError {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        use serde::ser::SerializeStruct;
        let mut st = s.serialize_struct("AppError", 3)?;
        match self {
            AppError::Validation { field, message } => {
                st.serialize_field("kind", "validation")?;
                st.serialize_field("field", field)?;
                st.serialize_field("message", message)?;
            }
            // El detalle interno (SQL, tablas) no se envía a la webview ni se registra.
            _ => {
                st.serialize_field("kind", "internal")?;
                st.serialize_field("field", &Option::<String>::None)?;
                st.serialize_field(
                    "message",
                    "Error interno al leer o guardar los datos locales.",
                )?;
            }
        }
        st.end()
    }
}

pub type AppResult<T> = Result<T, AppError>;
