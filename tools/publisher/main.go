// Command publisher writes a deterministic SHA-256 manifest for release artifacts.
package main

import (
	"crypto/sha256"
	"fmt"
	"io"
	"os"
	"path/filepath"
	"sort"
)

func main() {
	if len(os.Args) != 2 {
		fmt.Fprintln(os.Stderr, "usage: publisher <artifact-directory>")
		os.Exit(2)
	}

	root := os.Args[1]
	var paths []string
	err := filepath.Walk(root, func(path string, info os.FileInfo, walkErr error) error {
		if walkErr != nil {
			return walkErr
		}
		if info.Mode().IsRegular() && filepath.Base(path) != "SHA256SUMS" {
			paths = append(paths, path)
		}
		return nil
	})
	if err != nil {
		fail(err)
	}
	sort.Strings(paths)

	out, err := os.Create(filepath.Join(root, "SHA256SUMS"))
	if err != nil {
		fail(err)
	}
	defer out.Close()

	for _, path := range paths {
		file, openErr := os.Open(path)
		if openErr != nil {
			fail(openErr)
		}
		hash := sha256.New()
		_, copyErr := io.Copy(hash, file)
		closeErr := file.Close()
		if copyErr != nil {
			fail(copyErr)
		}
		if closeErr != nil {
			fail(closeErr)
		}
		_, err = fmt.Fprintf(out, "%x  %s\n", hash.Sum(nil), filepath.Base(path))
		if err != nil {
			fail(err)
		}
	}
}

func fail(err error) {
	fmt.Fprintln(os.Stderr, "publisher:", err)
	os.Exit(1)
}
