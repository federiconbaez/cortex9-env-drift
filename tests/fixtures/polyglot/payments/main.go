package main

import (
	"fmt"
	"os"
)

// os.Getenv("DECOY_GO_COMMENT")
func main() {
	key := os.Getenv("PAYMENTS_API_KEY")
	port := os.Getenv("PORT")
	t, ok := os.LookupEnv("GRPC_TIMEOUT_MS")
	help := `Configurá os.Getenv("DECOY_GO_RAW") antes`
	fmt.Println(key, port, t, ok, help)
}
