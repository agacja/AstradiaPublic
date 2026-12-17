package main

import (
	"encoding/json"
	"os"
	"strings"
	"testing"
)

// The Rust API reads this exact field before it drops the retired key column:
// a copy of this service that does not report it holds the drop back.
func TestVersionReportsThatTheLegacyColumnsAreUnused(t *testing.T) {
	body, err := json.Marshal(versionInfo())
	if err != nil {
		t.Fatal(err)
	}
	var got map[string]string
	if err := json.Unmarshal(body, &got); err != nil {
		t.Fatalf("version body %s: %v", body, err)
	}
	if got["legacyColumns"] != "unused" {
		t.Fatalf("legacyColumns = %q in %s", got["legacyColumns"], body)
	}
	if got["service"] != "server-go" {
		t.Fatalf("service = %q in %s", got["service"], body)
	}
	if _, ok := got["commit"]; !ok || len(got) != 3 {
		t.Fatalf("version body changed shape: %s", body)
	}
}

func TestCheckEnv(t *testing.T) {
	long := strings.Repeat("s", 32)
	valid := map[string]string{
		"DATABASE_URL":        "postgres://example.test/db",
		"JWT_SECRET":          long,
		"BOT_INTERNAL_SECRET": strings.Repeat("b", 32),
		// No length rule for the operator key: a short one still boots.
		"OPERATOR_API_KEY": "short",
	}
	with := func(overrides map[string]string) func(string) string {
		return func(name string) string {
			if v, ok := overrides[name]; ok {
				return v
			}
			return valid[name]
		}
	}

	if err := checkEnv(with(nil)); err != nil {
		t.Fatalf("valid configuration rejected: %v", err)
	}

	cases := []struct {
		name      string
		overrides map[string]string
		mentions  string
	}{
		{"missing database url", map[string]string{"DATABASE_URL": ""}, "DATABASE_URL"},
		{"missing jwt secret", map[string]string{"JWT_SECRET": ""}, "JWT_SECRET"},
		{"missing bot secret", map[string]string{"BOT_INTERNAL_SECRET": ""}, "BOT_INTERNAL_SECRET"},
		{"missing operator key", map[string]string{"OPERATOR_API_KEY": ""}, "OPERATOR_API_KEY"},
		{"short jwt secret", map[string]string{"JWT_SECRET": strings.Repeat("j", 31)}, "JWT_SECRET"},
	}
	for _, tc := range cases {
		t.Run(tc.name, func(t *testing.T) {
			err := checkEnv(with(tc.overrides))
			if err == nil {
				t.Fatal("configuration accepted")
			}
			if !strings.Contains(err.Error(), tc.mentions) {
				t.Fatalf("error %q does not name %s", err, tc.mentions)
			}
			for name, value := range tc.overrides {
				if value != "" && strings.Contains(err.Error(), value) {
					t.Fatalf("error leaks the value of %s", name)
				}
			}
		})
	}
}

func TestShortBotSecretWarnsButBoots(t *testing.T) {
	env := func(short bool) func(string) string {
		return func(name string) string {
			switch name {
			case "BOT_INTERNAL_SECRET":
				if short {
					return strings.Repeat("x", 31)
				}
				return strings.Repeat("x", 32)
			default:
				return strings.Repeat("s", 32)
			}
		}
	}
	if err := checkEnv(env(true)); err != nil {
		t.Fatalf("a short bot secret must not stop the service booting: %v", err)
	}
	if !weakBotSecret(env(true)) || weakBotSecret(env(false)) {
		t.Fatal("weakBotSecret must flag only a secret under the minimum length")
	}
}

func TestGoMemoryLimitFollowsTheContainer(t *testing.T) {
	files := func(content map[string]string) func(string) ([]byte, error) {
		return func(path string) ([]byte, error) {
			if v, ok := content[path]; ok {
				return []byte(v), nil
			}
			return nil, os.ErrNotExist
		}
	}
	noEnv := func(string) string { return "" }
	for _, c := range []struct {
		name  string
		env   func(string) string
		files map[string]string
		want  int64
	}{
		{"cgroup v2 limit", noEnv, map[string]string{cgroupV2MemoryMax: "536870912\n"}, 536870912 / 10 * 9},
		{"cgroup v2 unlimited", noEnv, map[string]string{cgroupV2MemoryMax: "max\n"}, 0},
		{"cgroup v1 limit", noEnv, map[string]string{cgroupV1MemoryMax: "1073741824\n"}, 1073741824 / 10 * 9},
		{"cgroup v1 unlimited", noEnv, map[string]string{cgroupV1MemoryMax: "9223372036854771712\n"}, 0},
		{"no cgroup", noEnv, nil, 0},
		{"garbage", noEnv, map[string]string{cgroupV2MemoryMax: "lots"}, 0},
		{"too small to be real", noEnv, map[string]string{cgroupV2MemoryMax: "1048576"}, 0},
		{"GOMEMLIMIT already set", func(k string) string {
			if k == "GOMEMLIMIT" {
				return "300MiB"
			}
			return ""
		}, map[string]string{cgroupV2MemoryMax: "536870912"}, 0},
	} {
		got, ok := goMemoryLimit(c.env, files(c.files))
		if got != c.want || ok != (c.want != 0) {
			t.Errorf("%s: %d %v, want %d", c.name, got, ok, c.want)
		}
	}
}
