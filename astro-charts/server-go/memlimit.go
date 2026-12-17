package main

import (
	"strconv"
	"strings"
)

// Where a container's memory limit is read from: cgroup v2, then v1.
const (
	cgroupV2MemoryMax = "/sys/fs/cgroup/memory.max"
	cgroupV1MemoryMax = "/sys/fs/cgroup/memory/memory.limit_in_bytes"
)

// containerMemoryLimit is the memory limit of the container the service runs
// in, if it has one: "max" (v2), or v1's near-2^63 "no limit", are none.
func containerMemoryLimit(read func(string) ([]byte, error)) (int64, bool) {
	for _, path := range []string{cgroupV2MemoryMax, cgroupV1MemoryMax} {
		raw, err := read(path)
		if err != nil {
			continue
		}
		n, err := strconv.ParseInt(strings.TrimSpace(string(raw)), 10, 64)
		if err != nil || n <= 0 || n >= 1<<50 {
			return 0, false
		}
		return n, true
	}
	return 0, false
}

// goMemoryLimit is the soft memory limit for the Go runtime in a container
// limited to limit bytes: 90% of it, leaving the headroom the GC guide asks
// for (https://go.dev/doc/gc-guide, "Memory limit"), so a burst of large
// replies makes the collector work harder before the container is killed.
// It is not set when GOMEMLIMIT is (the runtime has already applied that),
// or when the limit is outside 64 MiB .. 1 TiB, which is no real container.
func goMemoryLimit(getenv func(string) string, read func(string) ([]byte, error)) (int64, bool) {
	if getenv("GOMEMLIMIT") != "" {
		return 0, false
	}
	limit, ok := containerMemoryLimit(read)
	if !ok || limit < 64<<20 || limit > 1<<40 {
		return 0, false
	}
	return limit / 10 * 9, true
}
