package httpapi

import (
	"context"
	"encoding/json"
	"fmt"
	"net/http"
	"sort"
	"strings"
	"testing"

	"astradia/server-go/internal/store"
	"astradia/server-go/internal/store/storetest"
)

// wallFixture: a wall owned by "me" with comments by four friends. "chatty"
// wrote most of them; "plain" has no picture; "big" holds a picture stored
// over the cap; "pal" has an ordinary one. A stranger's comment, left over,
// is never listed.
func wallFixture(t *testing.T, api *testAPI) (pictures map[string][]byte) {
	t.Helper()
	ctx := context.Background()
	storetest.AddUsers(t, api.fixtures, "me", "chatty", "plain", "big", "pal", "stranger", "visitor")
	for _, f := range []string{"chatty", "plain", "big", "pal", "visitor"} {
		storetest.Befriend(t, api.fixtures, f, "me", "accepted")
	}
	pictures = map[string][]byte{
		"chatty":   fakeImage(t, "image/png", 15*1024),
		"big":      fakeImage(t, "image/png", store.MaxAvatarBytes+1),
		"pal":      fakeImage(t, "image/jpeg", 2048),
		"stranger": fakeImage(t, "image/png", 512),
	}
	for who, img := range pictures {
		img[len(img)-1] = byte(len(who)) // each picture different
		mime := "image/png"
		if who == "pal" {
			mime = "image/jpeg"
		}
		if _, err := api.fixtures.Exec(ctx, `UPDATE users SET avatar = $1, avatar_mime = $2 WHERE id = $3`, img, mime, who); err != nil {
			t.Fatal(err)
		}
	}
	authors := []string{"pal", "plain", "big"}
	for i := 0; i < 47; i++ {
		authors = append(authors, "chatty")
	}
	for i, author := range authors {
		if _, err := api.fixtures.Exec(ctx, `
			INSERT INTO profile_comments (id, profile_id, author_id, body, created_at)
			VALUES ($1, 'me', $2, $3, NOW() - make_interval(mins => $4))`,
			fmt.Sprintf("wc%02d", i), author, "comment "+fmt.Sprint(i), i); err != nil {
			t.Fatal(err)
		}
	}
	if _, err := api.fixtures.Exec(ctx, `
		INSERT INTO profile_comments (id, profile_id, author_id, body) VALUES ('wcx', 'me', 'stranger', 'left over')`); err != nil {
		t.Fatal(err)
	}
	return pictures
}

// Without the parameter a wall is sent exactly as it always was: every
// comment with its author's picture, nothing else added. Installed apps read
// this form.
func TestAWallWithoutThePictureMapIsUnchanged(t *testing.T) {
	api := newTestAPI(t)
	pictures := wallFixture(t, api)
	for who, path := range map[string]string{"me": "/wall", "visitor": "/friends/me/wall"} {
		code, reply := api.call(who, http.MethodGet, path, nil)
		if code != http.StatusOK {
			t.Fatalf("GET %s: %d %v", path, code, reply["_raw"])
		}
		if _, has := reply["pictures"]; has || len(reply) != 3 { // success, comments, _raw
			t.Fatalf("GET %s: the reply's fields changed: %v", path, keys(reply))
		}
		comments, _ := reply["comments"].([]any)
		if len(comments) != 50 {
			t.Fatalf("GET %s: %d comments, want 50", path, len(comments))
		}
		for _, row := range comments {
			c := row.(map[string]any)
			author := c["authorId"].(string)
			want := ""
			switch author {
			case "chatty":
				want = dataURL("image/png", pictures["chatty"])
			case "pal":
				want = dataURL("image/jpeg", pictures["pal"])
			}
			got, has := c["authorAvatar"]
			if want == "" && has || want != "" && got != want {
				t.Fatalf("GET %s: comment by %s carries the wrong picture", path, author)
			}
			if fields := keys(c); want != "" && fields != "[authorAvatar authorId authorNick body createdAt id]" ||
				want == "" && fields != "[authorId authorNick body createdAt id]" {
				t.Fatalf("GET %s: a comment's fields changed: %s", path, fields)
			}
		}
	}
}

// With ?pictures=map each author's picture comes once, in "pictures", and no
// comment carries one.
func TestAWallWithThePictureMapSendsEachPictureOnce(t *testing.T) {
	api := newTestAPI(t)
	pictures := wallFixture(t, api)
	chatty := dataURL("image/png", pictures["chatty"])
	for who, path := range map[string]string{"me": "/wall", "visitor": "/friends/me/wall"} {
		_, _, inline := api.rawCall(who, http.MethodGet, path, "")
		code, _, mapped := api.rawCall(who, http.MethodGet, path+"?pictures=map", "")
		if code != http.StatusOK {
			t.Fatalf("GET %s?pictures=map: %d %s", path, code, mapped)
		}
		var reply struct {
			Success  bool              `json:"success"`
			Comments []map[string]any  `json:"comments"`
			Pictures map[string]string `json:"pictures"`
		}
		if err := json.Unmarshal([]byte(mapped), &reply); err != nil {
			t.Fatal(err)
		}
		if !reply.Success || len(reply.Comments) != 50 {
			t.Fatalf("GET %s?pictures=map: %s", path, mapped)
		}
		if len(reply.Pictures) != 2 || reply.Pictures["chatty"] != chatty || reply.Pictures["pal"] != dataURL("image/jpeg", pictures["pal"]) {
			t.Fatalf("GET %s?pictures=map: pictures for %v", path, mapKeys(reply.Pictures))
		}
		for _, c := range reply.Comments {
			if _, has := c["authorAvatar"]; has {
				t.Fatalf("GET %s?pictures=map: a comment still carries a picture", path)
			}
		}
		// The 47 comments by one friend carried 47 copies of the picture.
		if n := strings.Count(inline, chatty); n != 47 {
			t.Fatalf("GET %s: %d copies of the chatty friend's picture, want 47", path, n)
		}
		if n := strings.Count(mapped, chatty); n != 1 {
			t.Fatalf("GET %s?pictures=map: %d copies of the chatty friend's picture, want 1", path, n)
		}
		t.Logf("GET %s: %d bytes; with ?pictures=map: %d bytes", path, len(inline), len(mapped))
		// The comments are otherwise the same, in the same order.
		var full struct {
			Comments []map[string]any `json:"comments"`
		}
		if err := json.Unmarshal([]byte(inline), &full); err != nil {
			t.Fatal(err)
		}
		for i := range full.Comments {
			delete(full.Comments[i], "authorAvatar")
			if a, b := fmt.Sprint(full.Comments[i]), fmt.Sprint(reply.Comments[i]); a != b {
				t.Fatalf("comment %d differs between the two forms:\n%s\n%s", i, a, b)
			}
		}
	}
	// Any other value of the parameter is the usual form.
	if _, reply := api.call("me", http.MethodGet, "/wall?pictures=inline", nil); reply["pictures"] != nil {
		t.Fatal("pictures=inline answered with a map")
	}
}

func keys(m map[string]any) string {
	out := make([]string, 0, len(m))
	for k := range m {
		if k != "_raw" {
			out = append(out, k)
		}
	}
	sort.Strings(out)
	return fmt.Sprint(out)
}

func mapKeys(m map[string]string) []string {
	out := make([]string, 0, len(m))
	for k := range m {
		out = append(out, k)
	}
	sort.Strings(out)
	return out
}
