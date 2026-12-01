CC ?= gcc
CFLAGS ?= -std=c11 -Wall -Wextra -O2 -fPIC -D_GNU_SOURCE
LDFLAGS ?= -shared -ldl -lpthread

LIB := libheap_intercept.so
OBJS := heap_intercept.o trace_writer.o

all: $(LIB)

$(LIB): $(OBJS)
	$(CC) -o $@ $^ $(LDFLAGS)

%.o: %.c trace_writer.h
	$(CC) $(CFLAGS) -c $< -o $@

clean:
	rm -f $(OBJS) $(LIB)

.PHONY: all clean
