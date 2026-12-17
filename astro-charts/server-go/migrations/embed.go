// Package migrations embeds the numbered up/down SQL files. go:embed must
// live next to the files, so this package only exports the FS; the runner
// (store.Migrate) lives with the pool it migrates.
package migrations

import "embed"

//go:embed *.sql
var FS embed.FS
