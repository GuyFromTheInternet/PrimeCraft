package net.minecraft.network.packet;

import java.io.DataInputStream;
import java.io.DataOutputStream;
import java.io.IOException;

public class ChatPacket extends Packet {
    public String message;

    public ChatPacket() {
    }

    public ChatPacket(String message) {
        if (message.length() > 119) {
            message = message.substring(0, 119);
        }

        this.message = message;
    }

    public void read(DataInputStream dis) throws IOException {
        this.message = readString(dis, 119);
    }

    public void write(DataOutputStream dos) throws IOException {
        writeString(this.message, dos);
    }

    public void handle(PacketListener listener) {
        listener.handleChat(this);
    }

    public int getEstimatedSize() {
        return this.message.length();
    }
}
