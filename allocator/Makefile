CC ?= gcc
AR ?= ar
CFLAGS ?= -std=c11 -Wall -Wextra -Wpedantic -O2 -fPIC
LDFLAGS ?=
PREFIX ?= /usr/local

LIB_STATIC := libheapscope_alloc.a
LIB_SHARED := libheapscope_alloc.so
OBJS := arena.o slab.o stats.o
TEST_BIN := test_allocator

all: $(LIB_STATIC) $(LIB_SHARED)

$(LIB_STATIC): $(OBJS)
	$(AR) rcs $@ $^

$(LIB_SHARED): $(OBJS)
	$(CC) -shared -o $@ $^ $(LDFLAGS)

%.o: %.c heap_alloc.h
	$(CC) $(CFLAGS) -c $< -o $@

test: $(TEST_BIN)
	./$(TEST_BIN)

$(TEST_BIN): ../tests/test_allocator.c $(LIB_STATIC)
	$(CC) -std=c11 -Wall -Wextra -Wpedantic -I. -o $@ ../tests/test_allocator.c $(LIB_STATIC)

clean:
	rm -f $(OBJS) $(LIB_STATIC) $(LIB_SHARED) $(TEST_BIN)

.PHONY: all test clean
