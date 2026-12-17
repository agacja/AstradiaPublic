// Package dayscore rates a day for a natal chart, and ranks a run of days.
//
// How a day is rated is WITHHELD FROM THE PUBLIC SOURCE: the weights are
// shared with a market model that is not published. In this source every day
// is rated neutral, with no contacts named. The shape of a rated day and the
// ranking of a window of days are here as they are.
package dayscore

import (
	"sort"
	"time"
)

// Hit is one transit contact on a given day.
type Hit struct {
	Transit string   `json:"transit"`
	Natal   string   `json:"natal"`
	Aspect  string   `json:"aspect"`
	Orb     float64  `json:"orb"`
	Score   float64  `json:"score"`
	Areas   []string `json:"areas"`
}

// Day is one scored date.
type Day struct {
	Date   string `json:"date"` // YYYY-MM-DD (UTC)
	Score  int    `json:"score"`
	Label  string `json:"label"`
	Hits   []Hit  `json:"hits"`
	Love   int    `json:"love"`
	Money  int    `json:"money"`
	Health int    `json:"health"`
}

func Label(score int) string {
	switch {
	case score >= 30:
		return "Excellent day"
	case score >= 10:
		return "Good day"
	case score <= -30:
		return "Difficult day"
	case score <= -10:
		return "Tense day"
	}
	return "Neutral day"
}

// ScoreDay rates one instant against a natal chart. Withheld: every day is
// neutral here.
func ScoreDay(_ map[string]float64, at time.Time) Day {
	return Day{Date: at.UTC().Format("2006-01-02"), Label: Label(0), Hits: []Hit{}}
}

// Range scores `days` consecutive days starting today (UTC), sampled at noon.
func Range(natal map[string]float64, from time.Time, days int) []Day {
	if days <= 0 {
		days = 14
	}
	if days > 120 {
		days = 120
	}
	out := make([]Day, 0, days)
	y, m, dd := from.UTC().Date()
	start := time.Date(y, m, dd, 12, 0, 0, 0, time.UTC)
	for i := 0; i < days; i++ {
		out = append(out, ScoreDay(natal, start.AddDate(0, 0, i)))
	}
	return out
}

// Best returns the n highest-scoring days, strongest first.
func Best(days []Day, n int) []Day {
	return pick(days, n, func(a, b Day) bool { return a.Score > b.Score })
}

// Worst returns the n lowest-scoring days, hardest first.
func Worst(days []Day, n int) []Day {
	return pick(days, n, func(a, b Day) bool { return a.Score < b.Score })
}

func pick(days []Day, n int, less func(a, b Day) bool) []Day {
	cp := make([]Day, len(days))
	copy(cp, days)
	sort.SliceStable(cp, func(i, j int) bool { return less(cp[i], cp[j]) })
	if n > 0 && len(cp) > n {
		cp = cp[:n]
	}
	if cp == nil {
		return []Day{}
	}
	return cp
}

// BestFor ranks by one life area instead of the overall score.
func BestFor(days []Day, area string, n int) []Day {
	val := func(d Day) int {
		switch area {
		case "love":
			return d.Love
		case "money":
			return d.Money
		case "health":
			return d.Health
		}
		return d.Score
	}
	return pick(days, n, func(a, b Day) bool { return val(a) > val(b) })
}
