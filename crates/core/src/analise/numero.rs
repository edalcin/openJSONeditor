//! Comparação entre um número escrito e o que ele vira ao passar por `f64`.

/// Informa se ler `literal` como `f64` e escrevê-lo de novo mudaria seu valor.
///
/// `literal` precisa ser um número válido do JSON.
pub(super) fn muda_em_f64(literal: &str) -> bool {
    // Até 15 algarismos sem expoente, o `f64` sempre devolve o mesmo valor.
    if literal.len() <= 15 && !literal.contains(['e', 'E']) {
        return false;
    }
    let Ok(lido) = literal.parse::<f64>() else { return true };
    if !lido.is_finite() {
        return true;
    }
    Decimal::novo(literal) != Decimal::novo(&format!("{lido:e}"))
}

/// Valor decimal exato: `0,ALGARISMOS × 10^expoente`, sem zeros nas pontas. O zero não tem
/// algarismos.
#[derive(PartialEq, Eq)]
struct Decimal {
    negativo: bool,
    algarismos: Vec<u8>,
    expoente: i64,
}

impl Decimal {
    fn novo(literal: &str) -> Self {
        let (negativo, literal) = match literal.strip_prefix('-') {
            Some(resto) => (true, resto),
            None => (false, literal),
        };
        let (mantissa, expoente) = literal.split_once(['e', 'E']).unwrap_or((literal, "0"));
        let (inteiro, fracao) = mantissa.split_once('.').unwrap_or((mantissa, ""));

        let mut algarismos: Vec<u8> = inteiro.bytes().chain(fracao.bytes()).collect();
        let zeros = algarismos.iter().take_while(|&&algarismo| algarismo == b'0').count();
        algarismos.drain(..zeros);
        while algarismos.last() == Some(&b'0') {
            algarismos.pop();
        }
        if algarismos.is_empty() {
            return Self { negativo: false, algarismos, expoente: 0 };
        }
        // Só um expoente que não cabe em `i64` falha, e nenhum `f64` finito chega perto dele.
        let limite = if expoente.starts_with('-') { i64::MIN } else { i64::MAX };
        let expoente = expoente
            .parse::<i64>()
            .unwrap_or(limite)
            .saturating_add(inteiro.len() as i64 - zeros as i64);
        Self { negativo, algarismos, expoente }
    }
}

#[cfg(test)]
mod tests {
    use super::muda_em_f64;

    #[test]
    fn grafias_diferentes_do_mesmo_valor_nao_mudam() {
        for literal in [
            "0",
            "-0",
            "1.10",
            "0.1",
            "100000000000000000000000",
            "1.0000000000000000000000",
            "0.000000000000000000000001",
            "9007199254740992",
            "1e+5",
            "0e99999999999999999999",
            "-1.5e-10",
            "1.7976931348623157e308",
            "5e-324",
        ] {
            assert!(!muda_em_f64(literal), "{literal}");
        }
    }

    #[test]
    fn valores_que_o_f64_nao_guarda_mudam() {
        for literal in [
            "1234567890123456789",
            "9007199254740993",
            "0.1234567890123456789",
            "1E400",
            "-1e400",
            "1e-400",
            "1e99999999999999999999",
            "1e-99999999999999999999",
        ] {
            assert!(muda_em_f64(literal), "{literal}");
        }
    }
}
