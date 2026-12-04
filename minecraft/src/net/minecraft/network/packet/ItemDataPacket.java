package net.minecraft.network.packet;

import java.io.DataInputStream;
import java.io.DataOutputStream;
import java.io.IOException;

public class ItemDataPacket extends Packet {
    public short itemId;
    public short auxValue;
    public byte[] data;

    public ItemDataPacket() {
        this.shouldDelay = true;
    }

    public void read(DataInputStream dis) throws IOException {
        this.itemId = dis.readShort();
        this.auxValue = dis.readShort();
        this.data = new byte[dis.readByte() & 0xFF];
        dis.readFully(this.data);
    }

    public void write(DataOutputStream dos) throws IOException {
        dos.writeShort(this.itemId);
        dos.writeShort(this.auxValue);
        dos.writeByte(this.data.length);
        dos.write(this.data);
    }

    public void handle(PacketListener listener) {
        listener.handleItemData(this);
    }

    public int getEstimatedSize() {
        return 4 + this.data.length;
    }
}
