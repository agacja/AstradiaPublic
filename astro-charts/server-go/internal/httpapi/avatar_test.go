package httpapi

import (
	"encoding/base64"
	"errors"
	"net/http"
	"net/http/httptest"
	"strings"
	"testing"

	"astradia/server-go/internal/store"
)

// Leading bytes that satisfy each type's magic check.
var avatarMagic = map[string][]byte{
	"image/png":  {0x89, 'P', 'N', 'G', 0x0D, 0x0A, 0x1A, 0x0A},
	"image/jpeg": {0xFF, 0xD8, 0xFF, 0xE0},
	"image/webp": []byte("RIFF\x00\x00\x00\x00WEBPVP8 "),
	"image/gif":  []byte("GIF89a"),
}

// fakeImage is size bytes that pass the magic check for mime.
func fakeImage(t *testing.T, mime string, size int) []byte {
	t.Helper()
	magic, ok := avatarMagic[mime]
	if !ok || size < len(magic)+8 {
		t.Fatalf("cannot build a %d-byte %s", size, mime)
	}
	return append(append([]byte{}, magic...), make([]byte, size-len(magic))...)
}

func dataURL(mime string, raw []byte) string {
	return "data:" + mime + ";base64," + base64.StdEncoding.EncodeToString(raw)
}

func TestDecodeAvatarEnforcesTheSizeCap(t *testing.T) {
	limit := store.MaxAvatarBytes
	if limit != 32*1024 {
		t.Fatalf("avatar cap is %d bytes; the owner's decision was 32KB", limit)
	}

	for mime := range avatarMagic {
		for name, size := range map[string]int{"small": 64, "exactly the cap": limit} {
			img := fakeImage(t, mime, size)
			raw, gotMime, err := decodeAvatar(dataURL(mime, img))
			if err != nil || gotMime != mime || len(raw) != size {
				t.Errorf("%s %s: %d bytes, %q, %v", mime, name, len(raw), gotMime, err)
			}
		}
		for name, size := range map[string]int{"one byte over": limit + 1, "the old 200KB": 200 * 1024} {
			if _, _, err := decodeAvatar(dataURL(mime, fakeImage(t, mime, size))); !errors.Is(err, errAvatarTooLarge) {
				t.Errorf("%s %s: %v, want too-large", mime, name, err)
			}
		}
	}

	png := fakeImage(t, "image/png", 64)
	for name, url := range map[string]string{
		"svg is not an accepted type":          dataURL("image/svg+xml", []byte("<svg xmlns='http://www.w3.org/2000/svg'/>")),
		"an unaccepted type, however large":    dataURL("image/svg+xml", make([]byte, limit*2)),
		"html":                                 dataURL("text/html", []byte("<script>alert(1)</script>")),
		"declared png, jpeg bytes":             dataURL("image/png", fakeImage(t, "image/jpeg", 64)),
		"declared gif, png bytes":              dataURL("image/gif", png),
		"mime with parameters":                 "data:image/png;charset=x;base64," + base64.StdEncoding.EncodeToString(png),
		"not a data URL":                       "https://example.test/a.png",
		"no base64 marker":                     "data:image/png," + string(png),
		"broken base64":                        "data:image/png;base64,@@@@",
		"empty picture":                        "data:image/png;base64,",
		"empty string":                         "",
		"small garbage under an accepted type": dataURL("image/png", []byte("definitely not a png")),
	} {
		if _, _, err := decodeAvatar(url); !errors.Is(err, errBadAvatar) {
			t.Errorf("%s: %v, want not-an-image", name, err)
		}
	}
}

// The upload route, with the production body limit and no database: every
// request here is refused before anything would be stored.
func TestAvatarUploadRefusalsCarryAClearCode(t *testing.T) {
	r := socialWithoutStore()
	put := func(body string) (int, string, string) {
		req := httptest.NewRequest(http.MethodPut, "/api/social/avatar", strings.NewReader(body))
		req.Header.Set("Content-Type", "application/json")
		w := httptest.NewRecorder()
		r.ServeHTTP(w, req)
		code, message := errorCode(t, w)
		return w.Code, code, message
	}
	upload := func(mime string, raw []byte) (int, string, string) {
		return put(`{"image":"` + dataURL(mime, raw) + `"}`)
	}
	limit := store.MaxAvatarBytes

	for name, size := range map[string]int{
		"one byte over the cap":      limit + 1,
		"twice the cap":              limit * 2,
		"the old maximum (200KB)":    200 * 1024,
		"larger than the body limit": 300 * 1024, // the read itself fails; same answer
	} {
		status, code, message := upload("image/png", fakeImage(t, "image/png", size))
		if status != http.StatusBadRequest || code != "AVATAR_TOO_LARGE" || !strings.Contains(message, "32KB") {
			t.Errorf("%s: %d %s %q", name, status, code, message)
		}
	}

	if status, code, _ := upload("image/svg+xml", []byte("<svg/>")); status != http.StatusBadRequest || code != "BAD_IMAGE" {
		t.Errorf("svg: %d %s", status, code)
	}
	if status, code, _ := upload("image/png", []byte("not a png at all")); status != http.StatusBadRequest || code != "BAD_IMAGE" {
		t.Errorf("wrong magic: %d %s", status, code)
	}
	for name, body := range map[string]string{"no image": `{}`, "not JSON": `image=...`, "empty image": `{"image":""}`} {
		if status, code, _ := put(body); status != http.StatusBadRequest || code != "BAD_REQUEST" {
			t.Errorf("%s: %d %s", name, status, code)
		}
	}
}
