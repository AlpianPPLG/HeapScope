.PHONY: all allocator intercept examples profiler test bench clean

all: allocator intercept examples profiler

allocator:
	$(MAKE) -C allocator

intercept:
	$(MAKE) -C intercept

examples:
	$(MAKE) -C examples

profiler:
	cd profiler && cargo build

test:
	$(MAKE) -C allocator test
	cd profiler && cargo test

bench:
	./scripts/benchmark.sh

clean:
	$(MAKE) -C allocator clean
	$(MAKE) -C intercept clean
	$(MAKE) -C examples clean
	cd profiler && cargo clean
	rm -rf bench heapscope-report
