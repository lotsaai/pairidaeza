import { Ids } from "pairidaeza/native";

/** A UUID version 7, from the `uuid` crate: ordered by creation time. */
export function newId(): string {
  return Ids.newId();
}
