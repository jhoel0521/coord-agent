//! Reglas de validación que PHP aplica distinto que el framework.
use laravel::validation::{Field, RuleError, ValidationRule};
use serde_json::Value;

/// El `boolean` de PHP no admite «true», «on» ni «yes», que el framework sí toma por verdaderos.
pub struct PhpBool;

impl ValidationRule for PhpBool {
    async fn validate(&self, field: &Field<'_>) -> Result<(), RuleError> {
        let value = field.value.and_then(|value| value.deserialize::<Value>().ok());
        let valid = match &value {
            Some(Value::Bool(_)) => true,
            Some(Value::Number(n)) => matches!(n.as_u64(), Some(0 | 1)),
            Some(Value::String(s)) => s == "0" || s == "1",
            _ => false,
        };

        if valid {
            Ok(())
        } else {
            Err(field.reject("The :attribute field must be true or false."))
        }
    }
}
