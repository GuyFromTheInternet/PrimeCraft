package net.minecraft.network.packet;

import java.io.DataInputStream;
import java.io.DataOutputStream;
import java.io.IOException;
import net.minecraft.world.item.ItemInstance;

public class ContainerSetContentPacket extends Packet {
    public int containerId;
    public ItemInstance[] items;

    public void read(DataInputStream dis) throws IOException {
        this.containerId = dis.readByte();
        short numItems = dis.readShort();
        this.items = new ItemInstance[numItems];

        for (int i = 0; i < numItems; i++) {
            short id = dis.readShort();
            if (id >= 0) {
                byte count = dis.readByte();
                short damage = dis.readShort();
                this.items[i] = new ItemInstance(id, count, damage);
            }
        }
    }

    public void write(DataOutputStream dos) throws IOException {
        dos.writeByte(this.containerId);
        dos.writeShort(this.items.length);

        for (int i = 0; i < this.items.length; i++) {
            if (this.items[i] == null) {
                dos.writeShort(-1);
            } else {
                dos.writeShort((short)this.items[i].id);
                dos.writeByte((byte)this.items[i].count);
                dos.writeShort((short)this.items[i].getAuxValue());
            }
        }
    }

    public void handle(PacketListener listener) {
        listener.handleContainerContent(this);
    }

    public int getEstimatedSize() {
        return 3 + this.items.length * 5;
    }
}
