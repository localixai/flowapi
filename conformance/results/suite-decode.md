# O3d: the JSON-Schema-Test-Suite through flowapi's decoders

Written by `cd conformance/suite-decode && cargo run --release`; do not edit. A decoder's verdict on every case of a group in scope equals the case's `valid`, both ways.

| File | Groups | Run | Out of scope | Cases | Agree | Failures |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| additionalProperties | 9 | 9 | 0 | 21 | 21 | 0 |
| allOf | 12 | 12 | 0 | 30 | 30 | 0 |
| anchor | 9 | 9 | 0 | 18 | 18 | 0 |
| anyOf | 8 | 8 | 0 | 18 | 18 | 0 |
| boolean_schema | 2 | 2 | 0 | 18 | 18 | 0 |
| const | 17 | 17 | 0 | 54 | 54 | 0 |
| contains | 20 | 20 | 0 | 68 | 68 | 0 |
| content | 4 | 4 | 0 | 18 | 18 | 0 |
| default | 3 | 3 | 0 | 7 | 7 | 0 |
| dependentRequired | 4 | 4 | 0 | 20 | 20 | 0 |
| dependentSchemas | 4 | 4 | 0 | 20 | 20 | 0 |
| dynamicRef | 21 | 21 | 0 | 44 | 44 | 0 |
| enum | 17 | 17 | 0 | 55 | 55 | 0 |
| format-date | 2 | 2 | 0 | 7 | 7 | 0 |
| format-date-time | 2 | 2 | 0 | 7 | 7 | 0 |
| format-duration | 2 | 2 | 0 | 7 | 7 | 0 |
| format-email | 2 | 2 | 0 | 7 | 7 | 0 |
| format-hostname | 2 | 2 | 0 | 7 | 7 | 0 |
| format-idn-email | 2 | 2 | 0 | 7 | 7 | 0 |
| format-idn-hostname | 2 | 2 | 0 | 7 | 7 | 0 |
| format-ipv4 | 2 | 2 | 0 | 7 | 7 | 0 |
| format-ipv6 | 2 | 2 | 0 | 7 | 7 | 0 |
| format-iri | 2 | 2 | 0 | 7 | 7 | 0 |
| format-iri-reference | 2 | 2 | 0 | 7 | 7 | 0 |
| format-json-pointer | 2 | 2 | 0 | 7 | 7 | 0 |
| format-regex | 2 | 2 | 0 | 7 | 7 | 0 |
| format-relative-json-pointer | 2 | 2 | 0 | 7 | 7 | 0 |
| format-time | 2 | 2 | 0 | 7 | 7 | 0 |
| format-unknown | 1 | 1 | 0 | 7 | 7 | 0 |
| format-uri | 2 | 2 | 0 | 7 | 7 | 0 |
| format-uri-reference | 2 | 2 | 0 | 7 | 7 | 0 |
| format-uri-template | 2 | 2 | 0 | 7 | 7 | 0 |
| format-uuid | 2 | 2 | 0 | 7 | 7 | 0 |
| id | 25 | 25 | 0 | 52 | 52 | 0 |
| if-then-else | 12 | 12 | 0 | 30 | 30 | 0 |
| infinite-loop-detection | 1 | 1 | 0 | 2 | 2 | 0 |
| items | 14 | 14 | 0 | 40 | 40 | 0 |
| maxItems | 2 | 2 | 0 | 6 | 6 | 0 |
| maxLength | 2 | 2 | 0 | 7 | 7 | 0 |
| maxProperties | 3 | 3 | 0 | 10 | 10 | 0 |
| maximum | 3 | 3 | 0 | 12 | 12 | 0 |
| minItems | 2 | 2 | 0 | 6 | 6 | 0 |
| minLength | 2 | 2 | 0 | 7 | 7 | 0 |
| minProperties | 2 | 2 | 0 | 10 | 10 | 0 |
| minimum | 3 | 3 | 0 | 15 | 15 | 0 |
| multipleOf | 6 | 6 | 0 | 13 | 13 | 0 |
| not | 9 | 9 | 0 | 40 | 40 | 0 |
| oneOf | 11 | 11 | 0 | 27 | 27 | 0 |
| pattern | 4 | 4 | 0 | 15 | 15 | 0 |
| patternProperties | 6 | 6 | 0 | 26 | 26 | 0 |
| properties | 6 | 6 | 0 | 28 | 28 | 0 |
| propertyNames | 6 | 6 | 0 | 22 | 22 | 0 |
| ref | 23 | 23 | 0 | 52 | 52 | 0 |
| required | 5 | 5 | 0 | 18 | 18 | 0 |
| type | 12 | 12 | 0 | 80 | 80 | 0 |
| unevaluatedItems | 29 | 29 | 0 | 71 | 71 | 0 |
| unevaluatedProperties | 44 | 44 | 0 | 129 | 129 | 0 |
| uniqueItems | 6 | 6 | 0 | 65 | 65 | 0 |
| vocabulary | 2 | 0 | 2 | 0 | 0 | 0 |
| **all** | 409 | 407 | 2 | 1314 | 1314 | 0 |

## Out of scope

- vocabulary 2 (schema that uses custom metaschema with no validation vocabulary): decode.dialect: decoders read the 2020-12 meta-schema; this `$schema` names another, whose vocabularies they do not know
- vocabulary 3 (ignore unrecognized optional vocabulary (dynamic anchor)): decode.dialect: decoders read the 2020-12 meta-schema; this `$schema` names another, whose vocabularies they do not know

## Failures

None.
