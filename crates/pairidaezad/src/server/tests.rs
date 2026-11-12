use super::*;
use jsonwebtoken::{DecodingKey, EncodingKey, Header, encode};
use serde_json::{Value, json};
const KEY: &[u8] = b"isolated-api-test-signing-key";
const AUDIENCE: &str = "pairidaeza-api";

#[test]
fn rsa_signature_is_verified_with_api_algorithm_policy() {
  // RFC 7515 Appendix A.2 uses an expired token without audience or subject.
  let token = concat!(
    "eyJhbGciOiJSUzI1NiJ9.",
    "eyJpc3MiOiJqb2UiLA0KICJleHAiOjEzMDA4MTkzODAsDQogImh0dHA6Ly9leGFt",
    "cGxlLmNvbS9pc19yb290Ijp0cnVlfQ.",
    "cC4hiUPoj9Eetdgtv3hF80EGrhuB__dzERat0XF9g2VtQgr9PJbu3XOiZj5RZmh7",
    "AAuHIm4Bh-0Qc_lF5YKt_O8W2Fp5jujGbds9uJdbF9CUAr7t1dnZcAcQjbKBYNX4",
    "BAynRFdiuB--f_nZLgrnbyTyWzO75vRK5h6xBArLIARNPvkSjtQBMHlb1L07Qe7K",
    "0GarZRmB_eSN9383LcOLn6_dO--xi12jzDwusC-eOkHWEsqtFZESc6BfI7noOPqv",
    "hJ1phCnvWh6IeYI2w9QOYEUipUTI8np6LbgGY9Fs98rqVt5AXLIhWkWywlVmtVrB",
    "p0igcN_IoypGlUPQGe77Rw"
  );
  let modulus = concat!(
    "ofgWCuLjybRlzo0tZWJjNiuSfb4p4fAkd_wWJcyQoTbji9k0l8W26mPddx",
    "HmfHQp-Vaw-4qPCJrcS2mJPMEzP1Pt0Bm4d4QlL-yRT-SFd2lZS-pCgNMs",
    "D1W_YpRPEwOWvG6b32690r2jZ47soMZo9wGzjb_7OMg0LOL-bSf63kpaSH",
    "SXndS5z5rexMdbBYUsLA9e-KXBdQOS-UTo7WTBEMa2R2CapHg665xsmtdV",
    "MTBQY4uDZlxvb3qCo5ZwKh9kG4LT6_I5IhlJH7aGhyxXFvUK-DWNmoudF8",
    "NAco9_h9iaGNj8q2ethFkMLs91kzk2PAcDTW9gb54h4FRWyuXpoQ"
  );
  let key = DecodingKey::from_rsa_components(modulus, "AQAB").unwrap();
  let mut validation = access_token_validation("joe", AUDIENCE);
  validation.set_required_spec_claims(&["iss", "exp"]);
  validation.validate_aud = false;
  validation.validate_exp = false;
  let claims = jsonwebtoken::decode::<Value>(token, &key, &validation).unwrap().claims;
  assert_eq!(claims["iss"], "joe");
  validation.validate_exp = true;
  assert!(matches!(
    jsonwebtoken::decode::<Value>(token, &key, &validation).unwrap_err().kind(),
    jsonwebtoken::errors::ErrorKind::ExpiredSignature
  ));
  let forged = token.replace("eyJpc3MiOiJqb2Ui", "eyJpc3MiOiJqb2Vi");
  assert!(jsonwebtoken::decode::<Value>(&forged, &key, &validation).is_err());
  let hmac = encode(
    &Header::new(Algorithm::HS256),
    &json!({"iss": "joe"}),
    &EncodingKey::from_secret(KEY),
  )
  .unwrap();
  assert!(matches!(
    jsonwebtoken::decode::<Value>(&hmac, &DecodingKey::from_secret(KEY), &validation)
      .unwrap_err()
      .kind(),
    jsonwebtoken::errors::ErrorKind::InvalidAlgorithm
  ));
}
