package net.minecraft.world.entity;

import java.io.DataInputStream;
import java.io.DataOutputStream;
import java.io.IOException;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
import net.minecraft.Pos;
import net.minecraft.network.packet.Packet;
import net.minecraft.world.item.ItemInstance;

public class SynchedEntityData {
    private static final HashMap<Class<?>, Integer> typeToConstant = new HashMap<>();
    private final Map<Integer, SynchedEntityData.DataItem> itemsById = new HashMap<>();
    private boolean isDirty;

    public <T> void define(int idd, T value) {
        Integer id = typeToConstant.get(value.getClass());
        if (id == null) {
            throw new IllegalArgumentException("Unknown data type: " + value.getClass());
        }

        if (idd > 31) {
            throw new IllegalArgumentException("Data value id is too big with " + idd + "! (Max is " + 31 + ")");
        }

        if (this.itemsById.containsKey(idd)) {
            throw new IllegalArgumentException("Duplicate id value for " + idd + "!");
        }

        SynchedEntityData.DataItem dataItem = new SynchedEntityData.DataItem(id, idd, value);
        this.itemsById.put(idd, dataItem);
    }

    public byte getByte(int id) {
        return (Byte)this.itemsById.get(id).getValue();
    }

    public int getInteger(int id) {
        return (Integer)this.itemsById.get(id).getValue();
    }

    public String getString(int id) {
        return (String)this.itemsById.get(id).getValue();
    }

    public <T> void set(int id, T value) {
        SynchedEntityData.DataItem dataItem = this.itemsById.get(id);
        if (!value.equals(dataItem.getValue())) {
            dataItem.setValue(value);
            dataItem.setDirty(true);
            this.isDirty = true;
        }
    }

    public static void pack(List<SynchedEntityData.DataItem> items, DataOutputStream output) throws IOException {
        if (items != null) {
            for (SynchedEntityData.DataItem it : items) {
                writeDataItem(output, it);
            }
        }

        output.writeByte(127);
    }

    public void packAll(DataOutputStream output) throws IOException {
        for (SynchedEntityData.DataItem cit : this.itemsById.values()) {
            writeDataItem(output, cit);
        }

        output.writeByte(127);
    }

    private static void writeDataItem(DataOutputStream output, SynchedEntityData.DataItem dataItem) throws IOException {
        int header = (dataItem.getType() << 5 | dataItem.getId() & 31) & 0xFF;
        output.writeByte(header);
        switch (dataItem.getType()) {
            case 0:
                output.writeByte((Byte)dataItem.getValue());
                break;
            case 1:
                output.writeShort((Short)dataItem.getValue());
                break;
            case 2:
                output.writeInt((Integer)dataItem.getValue());
                break;
            case 3:
                output.writeFloat((Float)dataItem.getValue());
                break;
            case 4:
                Packet.writeString((String)dataItem.getValue(), output);
                break;
            case 5:
                ItemInstance instance = (ItemInstance)dataItem.getValue();
                output.writeShort(instance.getItem().id);
                output.writeByte(instance.count);
                output.writeShort(instance.getAuxValue());
                break;
            case 6:
                Pos pos = (Pos)dataItem.getValue();
                output.writeInt(pos.x);
                output.writeInt(pos.y);
                output.writeInt(pos.z);
        }
    }

    public static List<SynchedEntityData.DataItem> unpack(DataInputStream input) throws IOException {
        ArrayList nearChunks = null;

        for (byte currentHeader = input.readByte(); currentHeader != 127; currentHeader = input.readByte()) {
            if (nearChunks == null) {
                nearChunks = new ArrayList();
            }

            int itemType = (currentHeader & 224) >> 5;
            int itemId = currentHeader & 31;
            SynchedEntityData.DataItem item = null;
            switch (itemType) {
                case 0:
                    item = new SynchedEntityData.DataItem(itemType, itemId, input.readByte());
                    break;
                case 1:
                    item = new SynchedEntityData.DataItem(itemType, itemId, input.readShort());
                    break;
                case 2:
                    item = new SynchedEntityData.DataItem(itemType, itemId, input.readInt());
                    break;
                case 3:
                    item = new SynchedEntityData.DataItem(itemType, itemId, input.readFloat());
                    break;
                case 4:
                    item = new SynchedEntityData.DataItem(itemType, itemId, Packet.readString(input, 64));
                    break;
                case 5:
                    short id = input.readShort();
                    byte count = input.readByte();
                    short auxValue = input.readShort();
                    item = new SynchedEntityData.DataItem(itemType, itemId, new ItemInstance(id, count, auxValue));
                    break;
                case 6:
                    int x = input.readInt();
                    int y = input.readInt();
                    int z = input.readInt();
                    item = new SynchedEntityData.DataItem(itemType, itemId, new Pos(x, y, z));
            }

            nearChunks.add(item);
        }

        return nearChunks;
    }

    public void assignValues(List<SynchedEntityData.DataItem> dataItems) {
        for (SynchedEntityData.DataItem dataItem : dataItems) {
            SynchedEntityData.DataItem dataItem2 = this.itemsById.get(dataItem.getId());
            if (dataItem2 != null) {
                dataItem2.setValue(dataItem.getValue());
            }
        }
    }

    static {
        typeToConstant.put(Byte.class, 0);
        typeToConstant.put(Short.class, 1);
        typeToConstant.put(Integer.class, 2);
        typeToConstant.put(Float.class, 3);
        typeToConstant.put(String.class, 4);
        typeToConstant.put(ItemInstance.class, 5);
        typeToConstant.put(Pos.class, 6);
    }

    public static class DataItem {
        private final int type;
        private final int id;
        private Object value;
        private boolean dirty;

        public DataItem(int type, int id, Object value) {
            this.id = id;
            this.value = value;
            this.type = type;
            this.dirty = true;
        }

        public int getId() {
            return this.id;
        }

        public void setValue(Object value) {
            this.value = value;
        }

        public Object getValue() {
            return this.value;
        }

        public int getType() {
            return this.type;
        }

        public void setDirty(boolean dirty) {
            this.dirty = dirty;
        }
    }
}
