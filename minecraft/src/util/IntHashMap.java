package util;

public class IntHashMap<V> {
    private transient IntHashMap.Entry<V>[] table;
    private transient int size;
    private int threshold;
    private final float loadFactor = 0.75F;
    private transient volatile int modCount;

    public IntHashMap() {
        this.threshold = 12;
        this.table = new IntHashMap.Entry[16];
    }

    private static int hash(int h) {
        h ^= h >>> 20 ^ h >>> 12;
        return h ^ h >>> 7 ^ h >>> 4;
    }

    private static int indexFor(int hash, int length) {
        return hash & length - 1;
    }

    public V get(int key) {
        int hash2 = hash(key);

        for (IntHashMap.Entry e = this.table[indexFor(hash2, this.table.length)]; e != null; e = e.next) {
            if (e.key == key) {
                return (V)e.value;
            }
        }

        return null;
    }

    public void put(int key, V value) {
        int hash2 = hash(key);
        int i = indexFor(hash2, this.table.length);

        for (IntHashMap.Entry e = this.table[i]; e != null; e = e.next) {
            if (e.key == key) {
                e.value = value;
            }
        }

        this.modCount++;
        this.addEntry(hash2, key, value, i);
    }

    private void resize(int newCapacity) {
        IntHashMap.Entry[] oldTable = this.table;
        int oldCapacity = oldTable.length;
        if (oldCapacity == 1073741824) {
            this.threshold = Integer.MAX_VALUE;
        } else {
            IntHashMap.Entry[] newTable = new IntHashMap.Entry[newCapacity];
            this.transfer(newTable);
            this.table = newTable;
            this.threshold = (int)(newCapacity * this.loadFactor);
        }
    }

    private void transfer(IntHashMap.Entry<V>[] newTable) {
        IntHashMap.Entry[] src = this.table;
        int newCapacity = newTable.length;

        for (int j = 0; j < src.length; j++) {
            IntHashMap.Entry e = src[j];
            if (e != null) {
                src[j] = null;

                while (true) {
                    IntHashMap.Entry next = e.next;
                    int i = indexFor(e.hash, newCapacity);
                    e.next = newTable[i];
                    newTable[i] = e;
                    e = next;
                    if (e == null) {
                        break;
                    }
                }
            }
        }
    }

    public V remove(int key) {
        IntHashMap.Entry item = this.removeEntryForKey(key);
        return (V)(item == null ? null : item.value);
    }

    final IntHashMap.Entry<V> removeEntryForKey(int key) {
        int hash2 = hash(key);
        int i = indexFor(hash2, this.table.length);
        IntHashMap.Entry prev = this.table[i];
        IntHashMap.Entry e = prev;

        while (e != null) {
            IntHashMap.Entry next = e.next;
            if (e.key == key) {
                this.modCount++;
                this.size--;
                if (prev == e) {
                    this.table[i] = next;
                } else {
                    prev.next = next;
                }

                return e;
            }

            prev = e;
            e = next;
        }

        return e;
    }

    public void clear() {
        this.modCount++;
        IntHashMap.Entry[] tab = this.table;

        for (int i = 0; i < tab.length; i++) {
            tab[i] = null;
        }

        this.size = 0;
    }

    private void addEntry(int hash, int key, V value, int bucketIndex) {
        IntHashMap.Entry e = this.table[bucketIndex];
        this.table[bucketIndex] = new IntHashMap.Entry<>(hash, key, value, e);
        if (this.size++ >= this.threshold) {
            this.resize(2 * this.table.length);
        }
    }

    private static class Entry<V> {
        final int key;
        Object value;
        IntHashMap.Entry<V> next;
        final int hash;

        Entry(int hash, int key, V value, IntHashMap.Entry<V> next) {
            this.value = value;
            this.next = next;
            this.key = key;
            this.hash = hash;
        }

        public final int getKey() {
            return this.key;
        }

        public final V getValue() {
            return (V)this.value;
        }

        public final boolean equals(Object that) {
            if (!(that instanceof IntHashMap.Entry)) {
                return false;
            }

            IntHashMap.Entry entry = (IntHashMap.Entry)that;
            Integer id = this.getKey();
            Integer k2 = entry.getKey();
            if (id == k2 || id != null && id.equals(k2)) {
                Object v1 = this.getValue();
                Object v2 = entry.getValue();
                if (v1 == v2 || v1 != null && v1.equals(v2)) {
                    return true;
                }
            }

            return false;
        }

        public final int hashCode() {
            return IntHashMap.hash(this.key);
        }

        public final String toString() {
            return this.getKey() + "=" + this.getValue();
        }
    }
}
