// The error the listing form throws for input it refuses before it calls the
// node. It lives apart from the form so the pure mappers can use it without
// importing the form.

import { HubError } from "../hub-error";

export class ListingInputError extends HubError {
  constructor(message: string) {
    super(message);
    this.name = "ListingInputError";
  }
}
