// Package synastry compares two people's charts: the fixed natal-to-natal
// contacts (the wiring of the relationship) and today's transits that strike
// both charts at once (the shared weather). Pure functions over longitude
// maps — no I/O, no birth data, so nothing here can leak what it never sees.
package synastry

import (
	"cmp"
	"fmt"
	"math"
	"slices"
)

type Aspect struct {
	APlanet string  `json:"aPlanet"`
	BPlanet string  `json:"bPlanet"`
	Aspect  string  `json:"aspect"`
	Orb     float64 `json:"orb"`
	Score   float64 `json:"score"`
	Meaning string  `json:"meaning"`
}

type SharedTransit struct {
	TransitPlanet string `json:"transitPlanet"`
	HitsA         string `json:"hitsA"`
	HitsB         string `json:"hitsB"`
	Meaning       string `json:"meaning"`
}

type Result struct {
	Score          int             `json:"score"`
	Label          string          `json:"label"`
	Headline       string          `json:"headline"`
	NatalAspects   []Aspect        `json:"natalAspects"`
	SharedTransits []SharedTransit `json:"sharedTransits"`
}

var planetOrder = []string{"Sun", "Moon", "Mercury", "Venus", "Mars", "Jupiter", "Saturn", "Uranus", "Neptune", "Pluto"}

type aspectDef struct {
	name  string
	angle float64
	orb   float64
	harm  string // easy | hard | blend
}

var aspects = []aspectDef{
	{"conjunction", 0, 6, "blend"},
	{"sextile", 60, 4, "easy"},
	{"square", 90, 5, "hard"},
	{"trine", 120, 5, "easy"},
	{"opposition", 180, 5, "hard"},
}

type pairMeaning struct {
	core   string
	easy   string
	hard   string
	weight float64
}

// Classical synastry pair meanings, keyed "A-B" in planetOrder order.
var pairs = map[string]pairMeaning{
	"Sun-Moon": {
		"The classic marriage contact. One person’s identity and the other’s feelings belong together.",
		"You support each other naturally.",
		"What one wants and what the other feels often differ, so take turns at deciding.",
		10},
	"Sun-Sun": {
		"Your identities are in direct contact.",
		"Your goals support each other.",
		"Both of you want to lead, so expect some rivalry.",
		6},
	"Moon-Moon": {
		"Your emotions are directly connected.",
		"You need similar things and feel comfortable together.",
		"Your moods clash, and one bad day can cause another.",
		7},
	"Venus-Mars": {
		"The main contact for physical attraction.",
		"You want each other in compatible ways.",
		"The attraction is strong and comes with friction.",
		9},
	"Venus-Venus": {
		"Your tastes and your ways of loving are connected.",
		"You like the same things and show love in the same way.",
		"You show love in different ways and have to learn each other’s.",
		5},
	"Sun-Venus": {
		"One of you finds the other beautiful and lovable.",
		"You like each other and enjoy being together.",
		"The admiration can turn into pressure to please.",
		7},
	"Moon-Venus": {
		"A contact of tenderness and care.",
		"It is one of the best contacts for living together.",
		"You care in different ways, so the comfort offered is not always the comfort needed.",
		7},
	"Sun-Saturn": {
		"A contact of commitment, common in long relationships.",
		"It brings loyalty and stability.",
		"It can feel like criticism or like a duty.",
		8},
	"Moon-Saturn": {
		"A serious emotional connection that lasts.",
		"You can depend on each other.",
		"One can feel judged and the other burdened.",
		8},
	"Venus-Saturn": {
		"Love with commitment.",
		"It grows slowly and lasts.",
		"Affection is held back at times, so say what you need.",
		7},
	"Mars-Saturn": {
		"One person’s drive meets the other’s discipline.",
		"You work well together on long tasks.",
		"One pushes while the other slows down, so divide the work clearly.",
		6},
	"Mars-Mars": {
		"Your energy and drive are directly connected.",
		"You act in the same direction and at the same pace.",
		"You compete and argue easily.",
		6},
	"Sun-Jupiter": {
		"One of you brings the other luck and confidence.",
		"You help each other grow.",
		"You promise and expect too much.",
		6},
	"Moon-Jupiter": {
		"A contact of emotional warmth and generosity.",
		"You lift each other’s mood.",
		"You comfort each other with too much of everything.",
		5},
	"Sun-Mars": {
		"One of you gives the other energy.",
		"You motivate each other and get things done.",
		"You provoke each other, and arguments start fast.",
		6},
	"Moon-Mars": {
		"What one does sets off what the other feels.",
		"You protect each other and react quickly.",
		"Tempers rise fast, so calm down before you talk.",
		6},
	"Mercury-Mercury": {
		"Your minds are directly connected.",
		"You think alike and understand each other quickly.",
		"You think differently and misunderstand each other at times.",
		4},
	"Sun-Mercury": {
		"One of you understands the other and can put it into words.",
		"You talk easily.",
		"You often have to explain yourselves.",
		4},
}

var outerNote = map[string]string{
	"Uranus":  "It brings excitement and a need for freedom.",
	"Neptune": "It brings empathy and idealism, so keep a realistic view.",
	"Pluto":   "It brings intensity and depth, and questions of power.",
	"Jupiter": "It brings generosity and growth.",
	"Saturn":  "It brings stability and responsibility.",
}

var beneficW = map[string]float64{
	"Sun": 1, "Moon": 1, "Mercury": 0.6, "Venus": 1.4, "Mars": -0.6,
	"Jupiter": 1.4, "Saturn": -0.8, "Uranus": -0.4, "Neptune": -0.3, "Pluto": -0.4,
}

func norm(d float64) float64 {
	d = math.Mod(d, 360)
	if d < 0 {
		d += 360
	}
	return d
}

func sep(a, b float64) float64 {
	d := math.Abs(norm(a) - norm(b))
	if d > 180 {
		d = 360 - d
	}
	return d
}

func pairKey(a, b string) string {
	ai, bi := indexOf(a), indexOf(b)
	if ai <= bi {
		return a + "-" + b
	}
	return b + "-" + a
}

func indexOf(p string) int {
	for i, n := range planetOrder {
		if n == p {
			return i
		}
	}
	return 99
}

// Compare runs the full synastry: natal longitudes of A and B, plus current
// transit longitudes for the shared-weather layer.
func Compare(natalA, natalB, current map[string]float64) *Result {
	list := []Aspect{} // non-nil: marshals as [] even with zero aspects
	raw, weightSum := 0.0, 0.0

	for _, pa := range planetOrder {
		la, ok := natalA[pa]
		if !ok {
			continue
		}
		for _, pb := range planetOrder {
			lb, ok := natalB[pb]
			if !ok {
				continue
			}
			d := sep(la, lb)
			for _, asp := range aspects {
				orb := math.Abs(d - asp.angle)
				if orb > asp.orb {
					continue
				}
				key := pairKey(pa, pb)
				pm, hasPair := pairs[key]
				tight := 1 - orb/(asp.orb+1)

				var pairW float64
				if hasPair {
					pairW = pm.weight
				} else {
					pairW = math.Round((math.Abs(beneficW[pa]) + math.Abs(beneficW[pb])) * 2)
				}
				natured := (beneficW[pa] + beneficW[pb]) / 2
				var sign float64
				switch asp.harm {
				case "easy":
					sign = 1
				case "hard":
					if natured > 0.8 {
						sign = 0.3
					} else {
						sign = -1
					}
				default: // blend
					if natured >= 0 {
						sign = 1
					} else {
						sign = -0.6
					}
				}
				score := math.Round(pairW*sign*tight*10) / 10

				var meaning string
				if hasPair {
					meaning = pm.core
					switch asp.harm {
					case "easy":
						meaning += " " + pm.easy
					case "hard":
						meaning += " " + pm.hard
					}
				} else {
					note := outerNote[pa]
					if note == "" {
						note = outerNote[pb]
					}
					if note == "" {
						note = "A minor contact in the background."
					}
					suffix := "The conjunction makes it a constant theme."
					if asp.harm == "easy" {
						suffix = "The angle is easy, so it helps more than it disturbs."
					} else if asp.harm == "hard" {
						suffix = "The angle is hard, so it shows most under stress."
					}
					meaning = note + " " + suffix
				}

				list = append(list, Aspect{pa, pb, asp.name, math.Round(orb*10) / 10, score, meaning})
				raw += score
				weightSum += pairW * tight
				break
			}
		}
	}

	// Stable, so contacts that count alike keep the order they were found in.
	slices.SortStableFunc(list, func(a, b Aspect) int {
		return cmp.Compare(math.Abs(b.Score), math.Abs(a.Score))
	})

	score := 0
	if weightSum > 0 {
		score = min(max(int(math.Round(raw/weightSum*100)), -100), 100)
	}

	label := "Crucible"
	switch {
	case score >= 55:
		label = "Kindred charts"
	case score >= 25:
		label = "Complementary"
	case score >= -10:
		label = "Mixed, workable"
	case score >= -40:
		label = "Challenging"
	}

	headline := fmt.Sprintf("%s (%+d). There are few close contacts between the two charts. You leave each other a lot of freedom.", label, score)
	if len(list) > 0 {
		top := list[0]
		headline = fmt.Sprintf("%s (%+d). The strongest contact: %s %s %s. %s",
			label, score, top.APlanet, top.Aspect, top.BPlanet, top.Meaning)
	}

	shared := sharedWeather(natalA, natalB, current)

	if len(list) > 14 {
		list = list[:14]
	}
	return &Result{Score: score, Label: label, Headline: headline, NatalAspects: list, SharedTransits: shared}
}

func sharedWeather(natalA, natalB, current map[string]float64) []SharedTransit {
	out := []SharedTransit{}
	movers := []string{"Jupiter", "Saturn", "Mars", "Venus", "Sun"}
	hit := func(natal map[string]float64, tLon float64) string {
		for _, p := range planetOrder {
			n, ok := natal[p]
			if !ok {
				continue
			}
			d := sep(tLon, n)
			for _, asp := range aspects {
				maxOrb := math.Min(3, asp.orb)
				if math.Abs(d-asp.angle) <= maxOrb {
					return asp.name + " " + p
				}
			}
		}
		return ""
	}
	for _, t := range movers {
		tLon, ok := current[t]
		if !ok {
			continue
		}
		hitA, hitB := hit(natalA, tLon), hit(natalB, tLon)
		if hitA == "" || hitB == "" {
			continue
		}
		var meaning string
		switch t {
		case "Jupiter", "Venus":
			meaning = t + " touches both of your charts now. It is a good time to make plans together."
		case "Saturn":
			meaning = "Saturn touches both of your charts now. It is a demanding time for both, so be patient with each other."
		case "Mars":
			meaning = "Mars touches both of your charts now. Both of you are more irritable than usual."
		default:
			meaning = "The Sun touches both of your charts now. It is a good time to be seen together."
		}
		out = append(out, SharedTransit{t, hitA, hitB, meaning})
	}
	return out
}
