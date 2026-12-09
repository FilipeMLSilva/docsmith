package handlers

type Base struct{}

type Server struct {
	Base
	Port int
}

func (s *Server) Start() error {
	return nil
}

func NewServer(port int) *Server {
	return &Server{Port: port}
}
