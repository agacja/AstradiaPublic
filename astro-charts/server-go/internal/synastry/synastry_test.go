package synastry

import (
	"strings"
	"testing"
)

func chart(longitudes ...float64) map[string]float64 {
	at := make(map[string]float64, len(planetOrder))
	for i, planet := range planetOrder {
		at[planet] = longitudes[i]
	}
	return at
}

// Three charts and a sky: the ones the API's comparison is tested with, which
// was recorded from this package.
var (
	a   = chart(211.2, 195.4, 233.7, 246.1, 112.9, 183, 312.4, 284.6, 286.5, 231.8)
	b   = chart(84.1, 340.2, 64.7, 48.7, 10.6, 104.9, 294.1, 278.2, 283.9, 225.4)
	c   = chart(280.9, 335, 296.2, 306.1, 250.3, 94.7, 285.8, 275.9, 282.1, 227.2)
	sky = chart(249, 160.2, 255.1, 225.3, 160, 148.4, 7.9, 62, 1.2, 304.3)
)

func TestComparisonIsTheOneTheAPIReads(t *testing.T) {
	for _, one := range []struct {
		name   string
		mine   map[string]float64
		theirs map[string]float64
		score  int
		label  string
		first  Aspect
		shared []string
	}{
		{"a and b", a, b, 6, "Mixed, workable", Aspect{APlanet: "Mars", BPlanet: "Saturn", Aspect: "opposition", Orb: 1.2, Score: -4.8}, []string{"Saturn", "Venus", "Sun"}},
		{"b and c", b, c, 6, "Mixed, workable", Aspect{APlanet: "Moon", BPlanet: "Sun", Aspect: "sextile", Orb: 0.7, Score: 8.6}, []string{"Saturn", "Mars", "Venus", "Sun"}},
		{"c and a", c, a, 26, "Complementary", Aspect{APlanet: "Saturn", BPlanet: "Moon", Aspect: "square", Orb: 0.4, Score: -7.5}, []string{"Saturn", "Venus", "Sun"}},
	} {
		t.Run(one.name, func(t *testing.T) {
			got := Compare(one.mine, one.theirs, sky)
			if got.Score != one.score || got.Label != one.label {
				t.Errorf("score %d %q, want %d %q", got.Score, got.Label, one.score, one.label)
			}
			if len(got.NatalAspects) != 14 {
				t.Errorf("%d contacts listed, want 14", len(got.NatalAspects))
			}
			first := got.NatalAspects[0]
			first.Meaning = ""
			if first != one.first {
				t.Errorf("first contact %+v, want %+v", first, one.first)
			}
			var shared []string
			for _, transit := range got.SharedTransits {
				shared = append(shared, transit.TransitPlanet)
			}
			if strings.Join(shared, " ") != strings.Join(one.shared, " ") {
				t.Errorf("the sky touches both with %v, want %v", shared, one.shared)
			}
		})
	}
}

func TestContactsThatCountAlikeKeepTheirOrder(t *testing.T) {
	// The same chart twice: every contact between two planets is found from
	// both sides and counts the same.
	got := Compare(a, a, sky).NatalAspects
	for i, one := range got[:len(got)-1] {
		next := got[i+1]
		mirrored := one.APlanet == next.BPlanet && one.BPlanet == next.APlanet && one.APlanet != one.BPlanet
		if mirrored && indexOf(one.APlanet) > indexOf(next.APlanet) && one.Score == next.Score {
			t.Errorf("%s %s stands before %s %s", one.APlanet, one.BPlanet, next.APlanet, next.BPlanet)
		}
	}
}

func TestEveryTextIsPlain(t *testing.T) {
	var texts []string
	for key, pair := range pairs {
		texts = append(texts, pair.core, pair.easy, pair.hard)
		planets := strings.Split(key, "-")
		if len(planets) != 2 || pairKey(planets[0], planets[1]) != key {
			t.Errorf("%q is not in the planets' own order", key)
		}
	}
	for _, note := range outerNote {
		texts = append(texts, note)
	}
	for _, reading := range []*Result{Compare(a, b, sky), Compare(b, c, sky), Compare(c, a, sky), Compare(nil, nil, nil)} {
		texts = append(texts, reading.Headline)
		for _, contact := range reading.NatalAspects {
			texts = append(texts, contact.Meaning)
		}
		for _, transit := range reading.SharedTransits {
			texts = append(texts, transit.Meaning)
		}
	}
	for _, text := range texts {
		if !strings.HasSuffix(text, ".") || strings.Contains(text, "..") {
			t.Errorf("%q does not end as a sentence", text)
		}
		if strings.ContainsAny(text, "!;—–'\"") || strings.Contains(text, "  ") {
			t.Errorf("%q is not in the house style", text)
		}
	}
}

func TestNothingKnownClaimsNothing(t *testing.T) {
	got := Compare(nil, nil, nil)
	if got.Score != 0 || len(got.NatalAspects) != 0 || len(got.SharedTransits) != 0 {
		t.Errorf("%+v", got)
	}
	if got.NatalAspects == nil || got.SharedTransits == nil {
		t.Error("an empty list is written as [] and not as null")
	}
}
