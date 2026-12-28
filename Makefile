# ffp-contract=off keeps the arithmetic identical in both languages.
CXXFLAGS ?= -O3 -std=c++20 -Wall -Wextra -Wpedantic -ffp-contract=off

all: exotic_options_cpp exotic_options_rs
exotic_options_cpp: $(wildcard cpp/*)
	$(CXX) $(CXXFLAGS) cpp/main.cpp -o $@
exotic_options_rs: $(wildcard rust/src/*)
	cd rust && cargo build --release -q && cp target/release/exotic-options ../exotic_options_rs
results: exotic_options_cpp
	./exotic_options_cpp run results
	python3 scripts/plot.py
# Unit tests in each language, then both programs must print exactly the same numbers.
test: all
	./exotic_options_cpp test
	cd rust && cargo test --release -q
	./exotic_options_cpp check > /tmp/exotic_options_cpp.txt
	./exotic_options_rs check > /tmp/exotic_options_rs.txt
	diff /tmp/exotic_options_cpp.txt /tmp/exotic_options_rs.txt && echo "C++ and Rust agree"
clean:
	rm -rf exotic_options_cpp exotic_options_rs rust/target
.PHONY: all results test clean
