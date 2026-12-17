package track

// Who opened a position is read from the order that opened it.
//
// How it is read is WITHHELD FROM THE PUBLIC SOURCE: it is what lets the
// product tell its own orders apart on a public ledger, and it must stay
// useless to everyone else. In this source no order is recognized, so every
// position is reported as unattributed.

import "astradia/server-go/internal/hlinfo"

// Origins reads who placed an order. The public source has no reader, and a
// nil *Origins is what every caller here holds.
type Origins struct{}

// OriginsFromEnv returns the reader this deployment uses: none here.
func OriginsFromEnv() *Origins { return nil }

// fillOwner names who placed the order behind a fill. Callers consult it only
// for a fill that opens a position (from flat, or the residual of a flip).
func fillOwner(hlinfo.Fill, *Origins) Owner { return OwnerUnattributed }
